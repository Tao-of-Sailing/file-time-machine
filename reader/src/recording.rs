// Automatic recording shares the v1 files and lock order with the Python plugin.
use crate::book::{history_changes, load_rounds, validate_rounds, validated_rounds, verified_changes, History, States};
use crate::capture::{self, snapshot_with_skips, ManualScope};
use crate::publish::{self, replace_json};
use crate::fs_at::{self, ancestor, dir_at, identity, Client, Dir};
use crate::store::{decode, sha256, Error, Result, Store};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const STATE: &str = "recording.json";
const ROUND_FILE: &str = "rounds.json";
const FAILURE: &str = "本次取样未能完成，请核对工程文件和外置存储。";
const WAITING: &str = "等待下一次任务触发。请在 Codex 设置中核对钩子信任。";

#[derive(Serialize, Deserialize)]
struct Task {
    key: String,
    turn: String,
    before: String,
    title: String,
    overlap: bool,
    shared: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    interrupted: Option<bool>,
}

#[derive(Serialize, Deserialize)]
struct State {
    schema: u32,
    enabled: bool,
    active: BTreeMap<String, Task>,
    paused: Vec<String>,
    closed: Vec<String>,
    warning: String,
    last: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rebase: Option<bool>,
    #[serde(default)]
    skipped: BTreeMap<String, String>,
}

fn load(store: &Store) -> Result<Option<State>> {
    let Some(data) = store.export(STATE)? else { return Ok(None) };
    let state: State = decode(&data)?;
    if state.schema != 1 {
        return Err(Error::Message("自动记录设置版本不兼容"));
    }
    Ok(Some(state))
}

pub(crate) fn unfinished(store: &Store) -> Result<bool> {
    Ok(load(store)?.is_some_and(|state| !state.active.is_empty()))
}

fn exports(store: &Store) -> Result<&Dir> {
    store.exports.as_ref().ok_or(Error::Message("历史库缺少导出目录"))
}

fn save(store: &Store, state: &State) -> Result<()> {
    replace_json(exports(store)?, STATE, state)
}

fn records() -> Result<PathBuf> {
    fs_at::records_root()
}

pub(crate) fn key(source: &Path) -> String {
    sha256(source.as_os_str().as_encoded_bytes())
}

// Keep the strict v1 round schema. Bare conversation UUIDs are the legacy
// Codex convention. A different host always uses a separate session namespace.
pub(crate) fn origin(row: &Value) -> Option<&'static str> {
    let session = row["session_id"].as_str()?;
    let (host, id) = session.strip_prefix("antigravity:").map(|id| ("antigravity", id))
        .unwrap_or(("codex", session));
    uuid::Uuid::parse_str(id).ok().filter(|id| !id.is_nil()).map(|_| host)
}

fn lock_records(path: &Path, root: &Path, create: bool, write: bool, client: Option<Client>) -> Result<Dir> {
    if !path.is_absolute() || fs_at::source_path(path)? != path {
        return Err(Error::Message("请选择完整、无符号链接的工程路径"));
    }
    let full = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    if path.starts_with(&full) || full.starts_with(path) {
        return Err(Error::Message("工程和外置记录目录不能互相包含"));
    }
    let source = fs_at::open_dir(path)?;
    if create {
        let parent = fs_at::open_dir(root.parent().unwrap())?;
        if ancestor(&parent, identity(&source)?)? {
            return Err(Error::Message("工程和外置记录目录不能互相包含"));
        }
        let leaf = root.file_name().and_then(|name| name.to_str()).ok_or(Error::Message("本机历史目录无效"))?;
        fs_at::mkdir_at(&parent, leaf)?;
    }
    let directory = fs_at::open_dir(root)?;
    fs_at::check_writable_storage(&directory)?;
    if ancestor(&directory, identity(&source)?)? || ancestor(&source, identity(&directory)?)? {
        return Err(Error::Message("工程和外置记录目录不能互相包含"));
    }
    fs_at::lock(&directory, write, client)?;
    Ok(directory)
}

fn open_store(root: &Dir, path: PathBuf, key: &str) -> Result<Option<Store>> {
    match dir_at(root, key) {
        Ok(dir) => Ok(Some(Store::from_root(path, &dir)?)),
        Err(Error::Io(err)) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

// The desktop home lists only local stores. Never scan a source tree or open Git here.
#[cfg(any(target_os = "macos", windows))]
pub fn library() -> Result<Value> {
    let path = records()?;
    if !path.try_exists()? { return Ok(json!([])); }
    if !fs_at::same_location(&path, &path.canonicalize()?) { return Err(Error::Message("本机历史目录包含链接")); }
    let root = fs_at::open_dir(&path)?;
    fs_at::check_writable_storage(&root)?;
    let mut projects = Vec::new();
    for id in fs_at::names(&root)? {
        if !crate::store::hex(&id, 64) { continue; }
        let summary = || -> Result<Value> {
            let store = open_store(&root, path.join(&id), &id)?.ok_or(Error::Message("记录不存在"))?;
            let rows = load_rounds(&store)?;
            let last = rows.iter().rev().find_map(|row| row["checkpoint"].as_str())
                .ok_or(Error::Message("尚无关联检查点"))?;
            let point = store.point(last)?;
            if key(Path::new(&point.source)) != id { return Err(Error::Message("工程与历史库不匹配")); }
            let names = crate::titles::load(&store).unwrap_or_default();
            let rounds: Vec<_> = rows.iter().map(|row| json!({
                "id":row["id"], "name":row["id"].as_str().and_then(|id| names.get(id)).cloned()
                    .unwrap_or_else(|| crate::titles::suggested(row)), "time":row["captured_at"], "tool":origin(row)
            })).collect();
            let source = point.source.as_str();
            #[cfg(windows)]
            let source = source.strip_prefix(r"\\?\").unwrap_or(source);
            Ok(json!({"id":id, "source":source, "name":Path::new(source).file_name().and_then(|s| s.to_str()),
                "time":point.captured_at, "rounds":rounds}))
        };
        projects.push(summary().unwrap_or_else(|e| json!({"id":id,"error":e.message()})));
    }
    projects.sort_by(|a,b| b["time"].as_str().cmp(&a["time"].as_str()));
    Ok(json!(projects))
}

#[cfg(any(target_os = "macos", windows))]
pub fn library_book(id: &str, round: Option<String>) -> Result<crate::Book> {
    if !crate::store::hex(id, 64) { return Err(Error::Message("工程编号无效")); }
    let path = records()?.join(id);
    if !fs_at::same_location(&path, &path.canonicalize()?) { return Err(Error::Message("历史库包含链接")); }
    Ok(crate::Book::native(path, round, None))
}

fn stable_id(value: &str) -> Result<String> {
    let mut name = uuid::Uuid::NAMESPACE_URL.as_bytes().to_vec();
    name.extend_from_slice(value.as_bytes());
    let hash = fs_at::sha1(&name)?;
    Ok(uuid::Builder::from_sha1_bytes(hash[..16].try_into().unwrap()).into_uuid().simple().to_string())
}

static BREAKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\r\n|[\r\n\x0B\x0C\x1C-\x1E\u0085\u2028\u2029]").unwrap());
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[.*?\]\((?:plugin|skill)://[^)]*\)").unwrap());
pub(crate) static SENSITIVE: LazyLock<Regex> = LazyLock::new(|| Regex::new(concat!(
    r"(?i)密码|密钥|口令|凭据|令牌|token|secret|password|passwd|authorization|api[ _-]?key|sk-|bearer|",
    r"://|/(?:Users|var/folders)/|\x60\x60\x60|(?-u:[\w-]{28,})"
)).unwrap());
static ATTACHMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^# Files mentioned by the user:[ \t]*(?:\r?\n|$)").unwrap()
});
static REQUEST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)^## My request(?: for Codex)?:[ \t]*").unwrap()
});

fn shorten(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

fn summary(text: &str, limit: usize) -> String {
    for line in BREAKS.split(text) {
        let cleaned = TAG.replace_all(line, "");
        let cleaned = cleaned.trim_matches([' ', '#', '>', '*', '-', '\t']);
        if cleaned.is_empty() { continue; }
        if SENSITIVE.is_match(cleaned) { return String::new(); }
        return shorten(cleaned.split(['。', '！', '？', '；']).next().unwrap().trim(), limit)
            .trim().to_owned();
    }
    String::new()
}

fn title(text: &str) -> String {
    let text = text.trim_start();
    if ATTACHMENT.is_match(text) {
        REQUEST.find(text).map(|m| {
            let request = &text[m.end()..];
            summary(request.split_once("<image ").map_or(request, |(first, _)| first), 40)
        }).unwrap_or_default()
    } else {
        summary(text, 40)
    }
}

fn collect(source: &Path, store: &Path, state: &mut State, before: Option<&str>, id: Option<&str>) -> Result<String> {
    let (id, _, skipped) = snapshot_with_skips(source, store, before, id)?;
    state.skipped = skipped;
    Ok(id)
}

fn changes(store: &Store, before: &str, after: &str) -> Result<States> {
    if before == after {
        return Ok(BTreeMap::new());
    }
    let old = store.point(before)?;
    let new = store.point(after)?;
    verified_changes(store, Some(&old), &new)
}

struct Round<'a> {
    id: &'a str,
    before: Option<&'a str>,
    after: &'a str,
    name: &'a str,
    note: &'a str,
    status: &'a str,
    session: &'a str,
    turn: &'a str,
}

fn append(store: &Store, row: Round, changed_paths: &States) -> Result<()> {
    let dir = exports(store)?;
    // An independent descriptor releases this lock on close.
    let guard = dir_at(dir, ".")?;
    publish::lock(&guard)?;
    let mut rows = load_rounds(store)?;
    let point = store.point(row.after)?;
    rows.push(json!({
        "id": row.id, "checkpoint": row.after, "before": row.before,
        "name": shorten(row.name, 40), "note": shorten(row.note, 200),
        "session_id": row.session, "turn_id": row.turn, "status": row.status,
        "number": rows.len() + 1, "changed_paths": changed_paths, "captured_at": point.captured_at,
    }));
    validate_rounds(store, &rows)?;
    replace_json(dir, ROUND_FILE, &json!({"schema": 1, "rounds": rows}))
}

fn close(state: &mut State, id: &str, after: &str) {
    state.last = after.to_owned();
    state.closed.push(id.to_owned());
    let excess = state.closed.len().saturating_sub(256);
    state.closed.drain(..excess);
}

struct Event<'a> {
    kind: &'a str,
    session: &'a str,
    turn: &'a str,
    id: &'a str,
    text: &'a str,
}

fn start(source: &Path, store: &Store, state: &mut State, event: Event) -> Result<()> {
    if !state.active.is_empty() {
        for row in validated_rounds(store)? {
            let id = row["id"].as_str().unwrap();
            if let Some(session) = state.active.iter().find_map(|(s,t)| (t.key == id).then(|| s.clone())) {
                state.active.remove(&session);
                close(state, id, row["checkpoint"].as_str().ok_or(Error::Message("任务缺少结束检查点"))?);
            }
        }
    }
    if state.active.get(event.session).is_some_and(|pending| pending.key == event.id)
        || state.closed.iter().any(|id| id == event.id)
    {
        return Ok(());
    }
    #[cfg(any(target_os = "macos", windows))]
    if !state.active.is_empty() {
        let detached: Vec<_> = state.active.iter()
            .filter(|(s,t)| crate::desktop::detached(source, s, &t.turn))
            .map(|(s,t)| (s.clone(), t.key.clone(), t.turn.clone())).collect();
        for (session, id, turn) in detached {
            finish(source, store, state, Event { kind:"MissingStop", session:&session, id:&id, turn:&turn, text:"" })?;
        }
    }
    state.warning = if state.active.remove(event.session).is_some() {
        "上次任务未收到结束事件，已重新取样。".to_owned()
    } else { String::new() };
    let previous = state.last.clone();
    let before = collect(source, &store.path, state, Some(&previous), None)?;
    let rebasing = state.rebase.take().unwrap_or(false) || !state.paused.is_empty();
    if before != previous && state.active.is_empty() && !rebasing {
        let changed = changes(store, &previous, &before)?;
        if !changed.is_empty() {
            append(store, Round { id: &before, before: Some(&previous), after: &before,
                name: "任务之间的变化", note: "来源未知。仅记录两个观测时点之间的差异。",
                status: "external", session: "", turn: "" }, &changed)?;
        }
    }
    for task in state.active.values_mut() {
        task.overlap = true;
    }
    let task = Task { key: event.id.to_owned(), turn: event.turn.to_owned(), before: before.clone(),
        overlap: !state.active.is_empty(), shared: !state.paused.is_empty(), title: title(event.text),
        note: None, interrupted: None };
    state.active.insert(event.session.to_owned(), task);
    state.last = before;
    save(store, state)
}

fn finish(source: &Path, store: &Store, state: &mut State, event: Event) -> Result<bool> {
    let Some(task) = state.active.get_mut(event.session).filter(|task| task.key == event.id) else {
        return Ok(false);
    };
    let mut saved = false;
    let interrupted = event.kind == "Interrupt";
    if interrupted {
        task.interrupted = Some(true);
        state.warning = "任务已中断，正在核对最终状态。".to_owned();
        save(store, state)?;
    }
    let rows = validated_rounds(store)?;
    let after = if let Some(row) = rows.iter().find(|row| row["id"] == event.id) {
        row["checkpoint"].as_str().ok_or(Error::Message("任务缺少结束检查点"))?.to_owned()
    } else {
        let before = state.active[event.session].before.clone();
        let after = match store.point(event.id) {
            Ok(point) if point.source == source.to_string_lossy() && point.auto => point.id,
            Ok(_) => return Err(Error::Message("终点记录与工程不匹配")),
            Err(Error::Io(err)) if err.kind() == io::ErrorKind::NotFound => {
                collect(source, &store.path, state, Some(&before), Some(event.id))?
            }
            Err(err) => return Err(err),
        };
        let changed = changes(store, &before, &after)?;
        // Concurrent hosts can observe the very same transition. Retain distinct
        // before/after pairs, but never publish the identical change twice.
        if state.active[event.session].overlap && !changed.is_empty() {
            if let Some(other) = rows.last().filter(|r| r["before"] == before
                && matches!(r["status"].as_str(), Some("overlap" | "interrupted" | "incomplete"))) {
                let published = other["checkpoint"].as_str().ok_or(Error::Message("检查点无效"))?;
                if changes(store, published, &after)?.is_empty() {
                    // The next task must point at the one visible published version.
                    close(state, event.id, published);
                    state.active.remove(event.session);
                    state.warning.clear();
                    save(store, state)?;
                    return Ok(false);
                }
            }
        }
        if let Some((path, kind)) = changed.first_key_value() {
            let task = &state.active[event.session];
            let mut status = if task.interrupted.unwrap_or(false) { "interrupted" } else { "completed" };
            let mut note = if status == "interrupted" { String::from("任务中断。") } else { String::new() };
            if event.kind == "MissingStop" {
                status = "incomplete";
                note = "缺少结束信号，在下一次任务开始前核对。文件归属未知。".into();
            } else if task.overlap {
                note.push_str("多项任务并发，文件归属未知。");
                if status == "completed" { status = "overlap"; }
            } else if task.shared {
                note.push_str("有聊天暂停，共享目录中的文件归属未知。");
            }
            let counts = ["新增", "修改", "删除"].into_iter().filter_map(|kind| {
                let count = changed.values().filter(|&&value| value == kind).count();
                (count > 0).then(|| format!("{kind} {count}"))
            }).collect::<Vec<_>>();
            note.push_str(&counts.join("、"));
            note.push('。');
            let suffix = task.note.as_deref().filter(|text| !text.is_empty())
                .map(str::to_owned).unwrap_or_else(|| summary(event.text, 120));
            note.push_str(&suffix);
            let name = if task.title.is_empty() {
                format!("{kind} {}", crate::store::basename(path))
            } else { task.title.clone() };
            append(store, Round { id: event.id, before: Some(&before), after: &after, name: &name,
                note: &note, status, session: event.session, turn: event.turn }, &changed)?;
            saved = status == "completed" && !task.shared;
        }
        after
    };
    close(state, event.id, &after);
    state.active.remove(event.session);
    state.warning.clear();
    save(store, state)?;
    Ok(saved)
}

pub fn handle(data: &Value) -> Result<bool> {
    let Some(kind @ ("UserPromptSubmit" | "Stop" | "Interrupt")) = data["hook_event_name"].as_str() else {
        return Ok(false);
    };
    if !data["agent_id"].is_null() && data["agent_id"] != "" && data["agent_id"] != false {
        return Ok(false);
    }
    let field = |name: &str| data[name].as_str().filter(|str| !str.is_empty());
    let (Some(project), Some(session), Some(turn)) = (field("cwd"), field("session_id"), field("turn_id")) else {
        return Ok(false);
    };
    let text = field(if kind == "UserPromptSubmit" { "prompt" } else { "last_assistant_message" }).unwrap_or_default();
    automatic(Path::new(project), session, |source, store, state, key| {
        let id = stable_id(&format!("{key}/{session}/{turn}"))?;
        let event = Event { kind, session, turn, id: &id, text };
        if kind == "UserPromptSubmit" { start(source, store, state, event).map(|_| false) }
        else { finish(source, store, state, event) }
    })
}

#[cfg(any(target_os = "macos", windows))]
pub(crate) fn desktop_start(path: &Path, session: &str, turn: &str, text: &str) -> Result<bool> {
    automatic(path, session, |source, store, state, key| {
        let id = stable_id(&format!("{key}/{session}/{turn}"))?;
        if state.closed.contains(&id) { return Ok(false); }
        if let Some(old) = state.active.get(session) {
            if old.key == id { return Ok(false); }
            let (previous, step) = (old.key.clone(), old.turn.clone());
            finish(source, store, state, Event { kind:"MissingStop", session, id:&previous, turn:&step, text:"" })?;
        }
        start(source, store, state, Event { kind:"PreInvocation", session, turn, id:&id, text })?;
        Ok(false)
    })
}

#[cfg(any(target_os = "macos", windows))]
pub(crate) fn desktop_stop(path: &Path, session: &str, step: u64, normal: bool, idle: bool, latest: Option<&str>) -> Result<bool> {
    if !idle && latest.is_none() { return Ok(false); }
    automatic(path, session, |source, store, state, _| {
        let Some(task) = state.active.get_mut(session) else { return Ok(false) };
        if task.turn != format!("step-{step}") { return Ok(false); }
        // "Send now" can change the user input after PreInvocation while
        // commands are still running. Compare only the existing safe titles.
        if latest.is_some_and(|text| !text.is_empty() && title(text) != task.title) {
            task.overlap = true;
            task.title = "同一聊天中的重叠任务".into();
            if !idle { save(store, state)?; return Ok(false); }
        }
        if !idle { return Ok(false); }
        let (id, turn) = (task.key.clone(), task.turn.clone());
        let kind = if normal { "Stop" } else { "Interrupt" };
        finish(source, store, state, Event { kind, session, id:&id, turn:&turn, text:"" })
    })
}

fn automatic(path: &Path, session: &str, apply: impl FnOnce(&Path, &Store, &mut State, &str) -> Result<bool>) -> Result<bool> {
    let source = fs_at::hook_source(path)?;
    let source = source.as_ref();
    let root = records()?;
    let key = key(source);
    let path = root.join(&key);
    // Disabled projects do not cause any traversal of the source tree.
    if !path.exists() {
        return Ok(false);
    }
    let directory = lock_records(source, &root, false, true, None)?;
    let Some(store) = open_store(&directory, path, &key)? else { return Ok(false) };
    let Some(mut state) = load(&store)? else { return Ok(false) };
    if !state.enabled || state.paused.iter().any(|paused| paused == session) {
        return Ok(false);
    }
    let result = apply(source, &store, &mut state, &key);
    if result.is_err() {
        // Reload the previously published state if writing rounds or the final state failed.
        // This retains the pending task and its frozen endpoint for the next event.
        if let Ok(Some(mut published)) = load(&store) {
            published.warning = match &result {
                Err(Error::Changed(s)) if s.contains("本次未归档") => s.clone(),
                _ => FAILURE.to_owned(),
            };
            let _ = save(&store, &published);
        }
    }
    result
}

pub fn configure(data: &Value) -> Result<Value> {
    configure_from(data, None)
}

pub fn configure_from(data: &Value, client: Option<Client>) -> Result<Value> {
    let action = data["action"].as_str().unwrap_or_default();
    if !matches!(action, "enable" | "pause" | "resume" | "disable") {
        return Err(Error::Message("未知记录操作"));
    }
    let source = fs_at::hook_source(Path::new(data["cwd"].as_str().ok_or(Error::Message("缺少工程目录"))?))?;
    let source = source.as_ref();
    let session = data["session_id"].as_str().filter(|id| !id.trim().is_empty())
        .ok_or(Error::Message("缺少聊天标识"))?;
    let root = records()?;
    let project = key(source);
    let path = root.join(&project);
    let enable = action == "enable";
    let not_enabled = Error::Message("请先为当前工程开启自动记录");
    if !enable && !path.exists() {
        return Err(not_enabled);
    }
    let directory = lock_records(source, &root, enable, true, client)?;
    let mut store = match open_store(&directory, path.clone(), &project) {
        // A prior enable may have stopped before publishing the format marker.
        // The capture writer checks that any partial initialization is its own.
        Err(Error::Io(error)) if enable && error.kind() == io::ErrorKind::NotFound => None,
        result => result?,
    };
    let state = store.as_ref().map(load).transpose()?.flatten();
    let mut state = match state {
        Some(state) if state.enabled => state,
        old if enable => {
            let rows = store.as_ref().map(validated_rounds).transpose()?.unwrap_or_default();
            let previous = rows.last().filter(|row| old.is_none() && row["status"] == "initial")
                .and_then(|row| row["checkpoint"].as_str());
            let mut state = State { schema: 1, enabled: true, active: BTreeMap::new(), paused: Vec::new(),
                closed: Vec::new(), warning: WAITING.to_owned(),
                last: String::new(), rebase: None, skipped: BTreeMap::new() };
            let first = collect(source, &path, &mut state, previous, None)?;
            store = open_store(&directory, path, &project)?;
            if previous != Some(&first) {
                append(store.as_ref().ok_or(Error::Message("外置历史库不可用"))?, Round {
                    id: &first, before: None, after: &first, name: "开启自动记录",
                    note: "当前工程的起始状态。", status: "initial", session, turn: "",
                }, &BTreeMap::new())?;
            }
            state.last = first;
            state
        }
        _ => return Err(not_enabled),
    };
    match action {
        "disable" => {
            state.enabled = false;
            state.active.clear();
            state.paused.clear();
            state.warning.clear();
        }
        "pause" if !state.paused.iter().any(|id| id == session) => {
            state.paused.push(session.to_owned());
            state.active.remove(session);
            for task in state.active.values_mut() { task.shared = true; }
            state.rebase = Some(true);
        }
        "resume" => {
            if let Some(index) = state.paused.iter().position(|id| id == session) {
                state.paused.remove(index);
                state.rebase = Some(true);
            }
        }
        _ => {}
    }
    save(&store.ok_or(Error::Message("外置历史库不可用"))?, &state)?;
    Ok(report(source, session, Some(&state)))
}

fn report(source: &Path, session: &str, state: Option<&State>) -> Value {
    let mut warning = state.map(|state| state.warning.as_str()).unwrap_or_default();
    if warning == WAITING && session.starts_with("antigravity:") {
        warning = "等待下一次任务触发。请在 Antigravity 中核对插件和钩子。";
    }
    json!({
        "project": source.file_name().and_then(|name| name.to_str()).unwrap_or_default(),
        "session_id": session, "enabled": state.is_some_and(|state| state.enabled),
        "paused": state.is_some_and(|state| state.paused.iter().any(|id| id == session)),
        "awaiting_end": state.is_some_and(|state| state.active.contains_key(session)),
        "warning": warning,
        "skipped": state.map(|state| json!(state.skipped)).unwrap_or_else(|| json!({})),
    })
}

// Only paths that changed somewhere belong on the map. A task can start from a
// different point than the preceding row ended on (e.g. after a pause).
fn map_presence(history: &History, rounds: &mut [Value], response: &mut Value) {
    let paths: BTreeSet<_> = rounds.iter().flat_map(|row| row["changes"].as_object().unwrap().keys()).cloned().collect();
    if paths.is_empty() { return; }
    let mut ranges: BTreeMap<&str, Vec<[usize; 2]>> = BTreeMap::new();
    for (index, row) in rounds.iter_mut().enumerate() {
        let (before, Some(after)) = history.bounds(row) else { continue };
        crate::book::describe_limits(row, before, after);
        let Some(before) = before else {
            let initial: Vec<_> = paths.iter().filter(|p| after.files.contains_key(*p)).collect();
            if !initial.is_empty() { row["initial_paths"] = json!(initial); }
            continue;
        };
        for path in &paths {
            let (Some(old), Some(new)) = (before.files.get(path), after.files.get(path)) else { continue };
            if old.sha256 != new.sha256 { continue; }
            let spans = ranges.entry(path).or_default();
            match spans.last_mut() {
                Some(span) if span[1] == index => span[1] += 1,
                _ => spans.push([index + 1, index + 1]),
            }
        }
    }
    if !ranges.is_empty() { response["unchanged_ranges"] = json!(ranges); }
}

pub fn panel(source: &Path, session: &str, list: bool, client: Client) -> Result<Value> {
    let source = fs_at::hook_source(source)?;
    let source = source.as_ref();
    let root = records()?;
    let project = key(source);
    let path = root.join(&project);
    let mut response = report(source, session, None);
    let mut rounds = Vec::new();
    if root.exists() {
        let directory = lock_records(source, &root, false, false, Some(client))?;
        if let Some(store) = open_store(&directory, path, &project)? {
            let settings = load(&store)?;
            response = report(source, session, settings.as_ref());
            if list {
                let history = History::open(&store)?;
                // Only a closed automatic task in this chat proves a save since the last enable.
                if let Some(state) = settings.as_ref().filter(|state| state.enabled) {
                    let closed = state.closed.iter().map(String::as_str).collect::<BTreeSet<_>>();
                    if let Some(index) = history.rows.iter().rposition(|row| {
                        row["session_id"] == session && row["turn_id"].as_str().is_some_and(|id| !id.is_empty())
                            && row["id"].as_str().is_some_and(|id| closed.contains(id))
                    }) {
                        response["confirmed_round"] = json!(index + 1);
                    }
                }
                let names = crate::titles::load(&store).unwrap_or_default();
                for (index, original) in history.rows.iter().enumerate() {
                    let mut row = original.clone();
                    crate::titles::decorate(&names,original,&mut row);
                    let changes = if row.get("before").is_none() {
                        let (before, after) = history.bounds(&row);
                        let (mut changes, _) = history_changes(&store, before, after)?;
                        changes.retain(|_, state| matches!(*state, "新增" | "修改" | "删除"));
                        row["captured_at"] = json!(after.map(|p| p.captured_at.as_str()).unwrap_or_default());
                        row["status"] = json!(if before.is_some() { "manual" } else { "initial" });
                        row["session_id"] = json!("");
                        json!(changes)
                    } else {
                        row.as_object_mut().unwrap().remove("changed_paths").unwrap_or_else(|| json!({}))
                    };
                    row["number"] = json!(index + 1);
                    row["changes"] = changes;
                    row["tool"] = json!(origin(&row));
                    rounds.push(row);
                }
                map_presence(&history, &mut rounds, &mut response);
                let warning = crate::storage::alert(&directory, &project, &history, settings.as_ref().map(|s| &s.skipped))
                    .unwrap_or_else(|_|Some("暂时无法核对工程容量，请在独立应用中查看。".into()));
                if let Some(message) = warning {
                    response["storage_warning"] = json!(message);
                }
            }
        }
    }
    response["project_id"] = json!(project);
    if list { response["rounds"] = json!(rounds); }
    Ok(response)
}

pub(crate) fn with_history<T>(source: &Path, client: Client, action: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
    let source = fs_at::hook_source(source)?;
    let source = source.as_ref();
    let root = records()?;
    let project = key(source);
    if !root.exists() { return Err(Error::Message("此工程没有已关联的任务记录")); }
    let directory = lock_records(source, &root, false, false, Some(client))?;
    let store = open_store(&directory, root.join(&project), &project)?
        .ok_or(Error::Message("此工程没有已关联的任务记录"))?;
    action(&store)
}

pub(crate) fn manual(name: &str, args: &Value, source: &Path, session: Option<&str>, client: Client) -> Result<Value> {
    let source = fs_at::hook_source(source)?;
    let source = source.as_ref();
    let root = records()?;
    let project = key(source);
    let path = root.join(&project);
    let directory = lock_records(source, &root, name == "begin", true, Some(client))?;
    let existing = open_store(&directory, path.clone(), &project)?;
    let begin = name == "begin";
    let field = |key: &str| args[key].as_str().unwrap_or_default();
    let mut state = existing.as_ref().map(load).transpose()?.flatten();
    if let Some(task) = session.and_then(|session| state.as_mut()?.active.get_mut(session)) {
        let previous = task.before.clone();
        if !begin {
            if field("previous") != previous { return Err(Error::Message("指定前序与当前自动任务不一致")); }
            crate::commands::manual_row(field("name").trim(), field("note"), &task.key, None)?;
            task.title = summary(field("name"), 40);
            task.note = Some(summary(field("note"), 200));
            save(existing.as_ref().unwrap(), state.as_ref().unwrap())?;
        }
        return Ok(json!({"checkpoint": previous, "automatic": true, "message": "任务结束后按实际净变化统一记录。"}));
    }
    let rows = existing.as_ref().map(validated_rounds).transpose()?.unwrap_or_default();
    let previous_row = rows.iter().rev().find(|row| row.get("before").is_none());
    let (previous, scope, title, note) = if begin {
        let include = args["files"].as_array().map(|list| list.iter().map(|s| s.as_str().unwrap().to_owned()).collect::<Vec<_>>());
        let visible = args["visible_project"] == true;
        if include.as_ref().is_some_and(|files| files.is_empty() || visible) {
            return Err(Error::Message("请选择文件清单或整个可见工程"));
        }
        let scope = ManualScope::new(include, visible)?;
        if let Some(row) = previous_row {
            let point = existing.as_ref().unwrap().point(row["checkpoint"].as_str().ok_or(Error::Message("关联检查点不存在"))?)?;
            if scope.include.is_some() && scope.include != point.include || visible && !point.visible_only {
                return Err(Error::Message("已有记录使用另一取样范围"));
            }
            return Ok(row.clone());
        }
        if scope.include.is_none() && !visible {
            return Err(Error::Message("首次记录需要明确选择非隐藏文件清单，或明确选择整个可见工程"));
        }
        (None, scope, "起始记录", "")
    } else {
        let point = existing.as_ref().ok_or(Error::Message("历史检查点不可用"))?.point(field("previous"))?;
        if point.source != source.to_string_lossy() { return Err(Error::Message("前序检查点属于其它工程")); }
        if point.auto { return Err(Error::Message("自动记录的起点只能用于对应的聊天任务")); }
        let scope = ManualScope::new(point.include, point.visible_only)?;
        (Some(field("previous")), scope, field("name"), field("note"))
    };
    let id = stable_id(&format!("{project}/{}/{title}", previous.unwrap_or("None")))?;
    let row = crate::commands::manual_row(title, note, &id, Some(&id))?;
    if let Some(recorded) = rows.iter().find(|row| row["id"] == id) {
        if recorded != &row { return Err(Error::Message("任务已记录，说明与已有记录不同")); }
        return Ok(row);
    }
    let mut points = existing.as_ref().map(Store::points).transpose()?.unwrap_or_default();
    points.retain(|point| !point.auto);
    if let Some(point) = points.last().filter(|point| point.id == id) {
        if point.source != source.to_string_lossy() || point.include != scope.include || point.visible_only != scope.visible_only {
            return Err(Error::Message("待恢复的检查点使用另一取样范围"));
        }
        points.pop();
    }
    if points.last().map(|p| p.id.as_str()) != previous {
        return Err(Error::Message("前序检查点已变化，请先查看最新任务"));
    }
    if !existing.as_ref().is_some_and(|store| store.point(&id).is_ok()) {
        capture::manual(source, &path, Some(&id), &scope)?;
    }
    let store = open_store(&directory, path, &project)?.ok_or(Error::Message("外置历史库不可用"))?;
    crate::commands::append_manual(&store, row.clone())?;
    Ok(row)
}


#[test]
fn private_path_in_title() {
    for prefix in ["Users", "var/folders"] {
        assert!(SENSITIVE.is_match(&format!("读取 /{prefix}/fixture/doc.txt")));
    }
    assert!(!SENSITIVE.is_match("调整正文"));
}
