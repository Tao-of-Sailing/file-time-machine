// The Desktop stdio process is shared. Its cwd is the plugin, never a workspace.
// The only join is the UUID supplied by the host on both sides of the bridge.
use crate::fs_at::{self, Dir};
use crate::publish::replace_json;
use crate::store::{decode, read_file, sha256, Error, Result};
use crate::recording;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const AMBIGUOUS: &str = "当前对话挂载了多个目录。请在 Antigravity 中打开仅含目标目录的项目。未采集任何文件。";
const INVALID: &str = "无法确认当前会话的唯一本机目录。请核对项目目录和钩子，未采集文件。";
const TTL: i64 = 24 * 60 * 60;

#[derive(Clone, Copy)]
pub enum Host { Codex, Antigravity }

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from).filter(|p| p.is_absolute())
}

fn support() -> Result<PathBuf> {
    let parent = fs_at::records_root()?.parent().unwrap().to_owned();
    if !fs_at::same_location(&parent, &parent.canonicalize()?) { return Err(Error::Message(INVALID)); }
    fs_at::source_path(&parent)
}

// Owner-only state, separate from both plugin directories and v1 histories.
// A new executable cannot inherit evidence of an earlier build's connection.
fn directory(host: Host, create: bool) -> Result<Dir> {
    directory_for(host, create, &std::env::current_exe()?)
}

fn directory_for(host: Host, create: bool, binary: &Path) -> Result<Dir> {
    let mut dir = fs_at::open_dir(&support()?)?;
    let (volume, file) = fs_at::file_info(&File::open(binary)?)?.identity;
    let tool = match host { Host::Antigravity => "antigravity", Host::Codex => "codex" };
    let name = format!("{tool}-{volume}-{file}");
    for part in ["FileTimeMachinePlugin", "connections", &name] {
        if create { fs_at::mkdir_at(&dir, part)?; }
        dir = fs_at::dir_at(&dir, part)?;
        fs_at::check_writable_storage(&dir)?;
    }
    Ok(dir)
}

fn nested(dir: &Dir, part: &str) -> Result<Dir> {
    fs_at::mkdir_at(dir, part)?;
    let child = fs_at::dir_at(dir, part)?;
    fs_at::check_writable_storage(&child)?;
    Ok(child)
}

// A lock lives only for the duration of an initialized stdio client, including
// when the host is killed. An old PID or a leftover status file is not proof.
pub(crate) fn connected(host: Host) -> Result<File> {
    let dir = nested(&directory(host, true)?, "mcp")?;
    match fs_at::create_at(&dir, "stdio") {
        Ok(_) => (),
        Err(Error::Io(e)) if e.kind() == io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e),
    }
    let lease = fs_at::read_at(&dir, "stdio")?;
    if fs_at::file_info(&lease)?.links != 1 { return Err(Error::Message(INVALID)); }
    lease.lock_shared()?;
    Ok(lease)
}

pub fn evidence(host: Host) -> Value {
    let Ok(exe) = std::env::current_exe() else { return json!({}) };
    evidence_for(host, &exe)
}

// On Windows the downloaded launcher is temporary. Only the stable installed
// executable owns the client connections, not the download or a previous build.
pub fn evidence_for(host: Host, binary: &Path) -> Value {
    let Ok(dir) = directory_for(host, false, binary) else { return json!({}) };
    let live = fs_at::dir_at(&dir, "mcp").and_then(|d| fs_at::read_at(&d, "stdio")).is_ok_and(|file| {
        fs_at::file_info(&file).is_ok_and(|info| info.links == 1)
            && matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock))
    });
    let time = |name| read_file(&dir, name).ok().and_then(|v| decode::<i64>(&v).ok());
    json!({"live":live, "hook_at":time("hook"), "saved_at":time("saved"), "error_at":time("error")})
}

pub(crate) fn observed(host: Host, result: &Result<bool>) {
    if let Ok(dir) = directory(host, true) {
        let now = chrono::Utc::now().timestamp_millis();
        let _ = replace_json(&dir, "hook", &now);
        match result {
            Ok(true) => { let _ = replace_json(&dir, "saved", &now); }
            Err(_) => { let _ = replace_json(&dir, "error", &now); }
            _ => {}
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Binding {
    path: Option<PathBuf>,
    identity: Option<(u64, u64)>,
    multiple: bool,
    updated: i64,
    background: bool,
    #[serde(default)]
    blocked: bool,
    #[serde(default)]
    detached: Option<u64>,
    #[serde(default)]
    latest: Option<u64>,
    #[serde(default)]
    step: Option<u64>,
    #[serde(default)]
    interrupted: bool,
}

fn uuid(s: &str) -> Option<Uuid> {
    let id = Uuid::parse_str(s).ok()?;
    (!id.is_nil() && s.len() == 36).then_some(id)
}

fn binding_name(id: Uuid) -> String { sha256(id.as_bytes()) }

fn load(dir: &Dir, id: Uuid) -> Result<Option<Binding>> {
    match read_file(dir, &binding_name(id)) {
        Ok(bytes) => decode(&bytes).map(Some),
        Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub(crate) fn project_identity(path: &Path) -> Result<(u64, u64)> {
    let parent = support()?;
    let home = fs_at::source_path(&home().ok_or(Error::Message(INVALID))?)?;
    if !path.is_absolute() || path.parent().is_none() || path == home || parent.starts_with(path)
        || path.starts_with(parent.join("FileTimeMachinePlugin")) || path.starts_with(parent.join("FileTimeMachineRecords"))
        || !fs_at::same_location(path, &path.canonicalize()?) {
        return Err(Error::Message(INVALID));
    }
    let source = fs_at::open_dir(path)?;
    let id = fs_at::identity(&source)?;
    if fs_at::ancestor(&fs_at::open_dir(&parent)?, id)? { return Err(Error::Message(INVALID)); }
    Ok(id)
}

pub(crate) fn resolve(meta: &Value) -> Result<Option<(PathBuf, String)>> {
    let Some(id) = meta["antigravity.google/conversation_id"].as_str().and_then(uuid) else { return Ok(None) };
    let dir = match directory(Host::Antigravity, false) {
        Ok(dir) => dir,
        Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let Some(binding) = load(&dir, id)? else { return Ok(None) };
    if binding.multiple { return Err(Error::Message(AMBIGUOUS)); }
    if binding.blocked {
        return Err(Error::Message("当前对话的目录已变化或无法确认。请核对目录，在目标工程新建对话。未采集文件。"));
    }
    let path = binding.path.ok_or(Error::Message(INVALID))?;
    if project_identity(&path).ok() != binding.identity || binding.identity.is_none() {
        return Err(Error::Message(INVALID));
    }
    // Never turn a known conflict into an invitation to look up a stale chat.
    if chrono::Utc::now().timestamp().abs_diff(binding.updated) > TTL as u64 { return Ok(None); }
    Ok(Some((path, format!("antigravity:{id}"))))
}

fn expire(dir: &Dir, now: i64) -> Result<()> {
    for key in fs_at::names(dir)? {
        if !crate::store::hex(&key, 64) { continue; }
        if fs_at::read_at(dir, &key).and_then(|file| Ok(chrono::DateTime::<chrono::Utc>::from(file.metadata()?.modified()?).timestamp()))
            .is_ok_and(|mtime| now.saturating_sub(mtime) > TTL) {
            fs_at::unlink_at(dir, &key)?;
        }
    }
    Ok(())
}

// A second chat can safely settle an abandoned task only when its own
// confirmed directory matches the original one. Never sample on revocation.
pub(crate) fn detached(path: &Path, session: &str, turn: &str) -> bool {
    let Some(id) = session.strip_prefix("antigravity:").and_then(uuid) else { return false };
    let Ok(dir) = directory(Host::Antigravity, false) else { return false };
    let Ok(Some(old)) = load(&dir, id) else { return false };
    old.detached.is_some_and(|step| turn == format!("step-{step}"))
        && old.path.as_deref() == Some(path) && old.identity.is_some() && project_identity(path).ok() == old.identity
}

fn process(p: &Value, id: Uuid, kind: &str, allowed: bool) -> Result<bool> {
    let paths = p["workspacePaths"].as_array().map(Vec::as_slice).unwrap_or_default();
    let now = chrono::Utc::now().timestamp();
    let dir = directory(Host::Antigravity, allowed)?;
    fs_at::lock(&dir, true, None)?;
    if allowed && kind == "SessionStart" { expire(&dir, now)?; }
    let previous = load(&dir, id)?;
    if !allowed && previous.is_none() { return Ok(false); }
    let mut binding = previous.filter(|v| now.abs_diff(v.updated) <= TTL as u64).unwrap_or_default();
    binding.updated = now;
    binding.multiple = paths.len() > 1;
    let key = binding_name(id);
    // Canonical Windows disk paths can arrive with either separator and with
    // or without the extended prefix. Use the same pinned path as Codex.
    let source = |v: &Value| fs_at::hook_source(Path::new(v.as_str()?)).ok().map(|p| p.into_owned());
    let current = match paths {
        [workspace] if allowed => source(workspace)
            .filter(|path| p["cwd"] == *workspace || source(&p["cwd"]).as_ref() == Some(path))
            .and_then(|path| project_identity(&path).ok().map(|identity| (path, identity))),
        _ => None,
    };
    // Pin the first verified location. Never redirect a panel to a new directory
    // merely because the conversation UUID (or the pathname) stayed the same.
    let Some((path, identity)) = current.filter(|(path, identity)| binding.path.is_none()
        || binding.path.as_ref() == Some(path) && binding.identity == Some(*identity)) else {
        binding.blocked = true;
        binding.detached = binding.step.take().or(binding.detached);
        binding.background = false;
        replace_json(&dir, &key, &binding)?;
        return Ok(false);
    };
    binding.blocked = false;
    binding.path = Some(path.clone());
    binding.identity = Some(identity);
    let session = format!("antigravity:{id}");
    match (kind, p["initialNumSteps"].as_u64(), binding.step) {
        ("PreInvocation", Some(step), _) if p["invocationNum"] == 0 => {
            if binding.latest.is_some_and(|last| step < last || step == last && binding.step != Some(step)) {
                return Ok(false);
            }
            binding.latest = Some(step);
            if binding.background {
                replace_json(&dir, &key, &binding)?;
                return Ok(false);
            }
            binding.step = Some(step);
            binding.detached = None;
            binding.interrupted = false;
            replace_json(&dir, &key, &binding)?;
            recording::desktop_start(&path, &session, &format!("step-{step}"), p["lastUserInput"].as_str().unwrap_or(""))
        }
        ("Stop", _, Some(step)) if p["fullyIdle"].is_boolean() => {
            binding.interrupted |= !matches!(p["terminationReason"].as_str(), Some("NO_TOOL_CALL" | "TERMINAL_STEP_TYPE"));
            let idle = p["fullyIdle"] == true;
            let latest = p["lastUserInput"].as_str().filter(|_| binding.background);
            let saved = recording::desktop_stop(&path, &session, step, !binding.interrupted, idle, latest)?;
            binding.background = !idle;
            if idle { binding.step = None; }
            replace_json(&dir, &key, &binding)?;
            Ok(saved)
        }
        _ => {
            replace_json(&dir, &key, &binding)?;
            Ok(false)
        }
    }
}

// App, CLI and IDE can discover the same global plugin. Only compare the
// documented App path supplied in the hook; never open a transcript or log.
fn app_event(p: &Value, id: Uuid) -> bool {
    let Some(home) = home() else { return false };
    let Some(transcript) = p["transcriptPath"].as_str() else { return false };
    let expected = home.join(".gemini/antigravity/brain").join(id.to_string());
    #[cfg(windows)]
    return expected.to_str().is_some_and(|root| windows_app_path(root, transcript));
    #[cfg(not(windows))]
    return Path::new(transcript).starts_with(expected)
        && !Path::new(transcript).components().any(|c| c == std::path::Component::ParentDir);
}

#[cfg(any(windows, test))]
fn windows_app_path(root: &str, supplied: &str) -> bool {
    let normalize = |s: &str| s.strip_prefix(r"\\?\").unwrap_or(s).replace('\\', "/").to_ascii_lowercase();
    let supplied = normalize(supplied);
    supplied.starts_with(&(normalize(root) + "/"))
        && !supplied.split('/').any(|part| part == "..")
}

#[test]
fn windows_desktop_only() {
    let root = r"X:\Fixture\中文 用户\.gemini\antigravity\brain\1234";
    assert!(windows_app_path(root, r"\\?\x:\Fixture\中文 用户\.gemini\antigravity\brain\1234\log"));
    assert!(windows_app_path(root, "X:/Fixture/中文 用户/.gemini/antigravity/brain/1234/log"));
    assert!(!windows_app_path(root, &format!("{root}5/log")));
    assert!(!windows_app_path(root, &format!("{root}/../other/log")));
    assert!(!windows_app_path(root, "X:/Fixture/中文 用户/.gemini/antigravity-ide/brain/1234/log"));
}

pub(crate) fn safe_location(p: &Value) -> bool {
    let Ok(base) = support() else { return false };
    let plugin = base.join("FileTimeMachinePlugin");
    let outside = |path: &Path| !base.starts_with(path) && !path.starts_with(&plugin);
    let workspaces = p["workspacePaths"].as_array().map(Vec::as_slice).unwrap_or_default();
    workspaces.iter().chain([&p["cwd"]]).filter_map(Value::as_str).filter(|s|!s.is_empty())
        .map(Path::new).all(|path| outside(path) && !path.canonicalize().is_ok_and(|real| !outside(&real)))
}

pub(crate) fn hook(p: &Value, in_scope: bool) {
    if let (Some(kind @ ("SessionStart" | "PreInvocation" | "PostInvocation" | "Stop")), Some(id)) =
        (p["hookEventName"].as_str(), p["conversationId"].as_str().and_then(uuid)) {
        if app_event(p, id) {
            let allowed = in_scope && safe_location(p);
            let result = process(p, id, kind, allowed);
            if allowed { observed(Host::Antigravity, &result); }
        }
    }
    // Never inject text into the conversation or force a continuation.
    println!("{}", if p["hookEventName"] == "Stop" { r#"{"decision":"allow"}"# } else { "{}" });
}
