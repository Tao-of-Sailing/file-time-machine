use crate::store::{hex, is_relative, same_location, verified, Entry, Error, GitRef, Point, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const LOST: Error = Error::Unavailable("历史来源不可用：无法从本机仓库读取固定提交。");
const MISSING: Error = Error::Unavailable("历史来源不可用：固定提交缺少文件对象。");

fn command(point: &Point) -> Result<Command> {
    let reference = point.git.as_ref().ok_or(LOST)?;
    let prefix = &reference.prefix;
    if !reference.repository.is_absolute() || !(hex(&reference.commit, 40) || hex(&reference.commit, 64))
        || (!prefix.is_empty() && !prefix.strip_suffix('/').is_some_and(is_relative))
    {
        return Err(Error::Message("项目提交定位无效"));
    }
    let resolved = reference.repository.canonicalize().map_err(|_| LOST)?;
    if !same_location(&reference.repository, &resolved) {
        return Err(Error::Unavailable("历史来源不可用：仓库位置含符号链接。"));
    }
    let mut command = base().ok_or(LOST)?;
    command.arg("--git-dir").arg(&reference.repository);
    Ok(command)
}

fn base() -> Option<Command> {
    let mut command = Command::new(git_binary()?);
    for (key, _) in std::env::vars_os().filter(|(key, _)| key.to_string_lossy().starts_with("GIT_")) {
        command.env_remove(key);
    }
    command.envs([
        ("GIT_OPTIONAL_LOCKS", "0"), ("GIT_NO_REPLACE_OBJECTS", "1"), ("GIT_NO_LAZY_FETCH", "1"),
        ("GIT_ALLOW_PROTOCOL", ""), ("GIT_CONFIG_NOSYSTEM", "1"), ("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" }),
        ("GIT_TERMINAL_PROMPT", "0"),
    ]);
    command.args(["--literal-pathspecs", "-c", "core.fsmonitor=false"]).stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    Some(command)
}

#[cfg(not(windows))]
fn git_binary() -> Option<PathBuf> { Some(PathBuf::from("/usr/bin/git")) }

#[cfg(windows)]
fn git_binary() -> Option<PathBuf> {
    [("ProgramFiles", "Git/cmd/git.exe"), ("ProgramFiles(x86)", "Git/cmd/git.exe"),
        ("LOCALAPPDATA", "Programs/Git/cmd/git.exe")].into_iter()
        .filter_map(|(base, path)| std::env::var_os(base).map(|dir| PathBuf::from(dir).join(path)))
        .find(|path| path.is_absolute() && path.is_file())
}

pub fn matching_commit(source: &Path, mut point: Point) -> (BTreeMap<String, Entry>, Option<GitRef>) {
    let candidate = (|| {
        for dir in source.ancestors() {
            let marker = dir.join(".git");
            if marker.is_symlink() { return None; }
            if marker.exists() { break; }
            if dir.parent().is_none() { return None; }
        }
        let at_source = || {
            let mut command = base()?;
            command.arg("-C").arg(source);
            Some(command)
        };
        let read = |args: &[&str]| {
            let output = at_source()?.args(args).output().ok()?;
            let value = String::from_utf8(output.stdout).ok()?;
            output.status.success().then(|| value.strip_suffix('\n').unwrap_or(&value).to_owned())
        };
        let repository = PathBuf::from(read(&["rev-parse", "--absolute-git-dir"])?);
        let commit = read(&["rev-parse", "--verify", "HEAD^{commit}"])?;
        let prefix = read(&["rev-parse", "--show-prefix"])?;
        let mut index = at_source()?;
        index.args(["diff-index", "--cached", "--quiet", "--no-ext-diff", "--no-textconv",
            "--ignore-submodules=all", &commit, "--"]);
        if let Some(include) = &point.include {
            index.args(include);
        } else {
            index.arg(".");
        }
        if !index.status().ok()?.success() { return None; }
        Some(GitRef { repository, commit, prefix })
    })();
    point.git = candidate;
    if point.git.is_some() && verify(&point).is_err() {
        point.git = None;
    }
    (point.files, point.git)
}

pub fn content(point: &Point, path: &str) -> Result<Vec<u8>> {
    let mut command = command(point)?;
    let reference = point.git.as_ref().unwrap();
    let output = command.args(["cat-file", "blob"])
        .arg(format!("{}:{}{}", reference.commit, reference.prefix, path)).output().map_err(|_| LOST)?;
    if !output.status.success() {
        return Err(LOST);
    }
    Ok(output.stdout)
}

pub fn verify(point: &Point) -> Result<()> {
    let mut command = command(point)?;
    let reference = point.git.as_ref().unwrap();
    let tree = format!("{}:{}", reference.commit, reference.prefix.trim_end_matches('/'));
    let list = command.args(["ls-tree", "-r", "-z", &tree, "--"])
        .args(point.include.as_deref().unwrap_or_default()).output().map_err(|_| LOST)?;
    if !list.status.success() {
        return Err(LOST);
    }
    let mut blobs = BTreeMap::<String, BTreeSet<&str>>::new();
    let mut paths = BTreeSet::new();
    for row in list.stdout.split(|b| *b == 0).filter(|row| !row.is_empty()) {
        let row = std::str::from_utf8(row).map_err(|_| LOST)?;
        let (head, path) = row.split_once('\t').ok_or(LOST)?;
        let mut fields = head.split_ascii_whitespace();
        let mode = fields.next().ok_or(LOST)?;
        let kind = fields.next().ok_or(LOST)?;
        let oid = fields.next().ok_or(LOST)?;
        if !matches!(mode, "100644" | "100755") || kind != "blob"
            || point.visible_only && path.split('/').any(|part| part.starts_with('.'))
            || point.include.as_ref().is_some_and(|list| !list.iter().any(|p| p == path)) {
            continue;
        }
        if !hex(oid, reference.commit.len()) {
            return Err(LOST);
        }
        paths.insert(path);
        if let Some(entry) = point.files.get(path) {
            blobs.entry(oid.to_owned()).or_default().insert(&entry.sha256);
        }
    }
    if paths.into_iter().ne(point.files.keys().map(String::as_str)) {
        return Err(Error::Message("项目提交与检查点文件清单不符"));
    }
    if blobs.is_empty() {
        return Ok(());
    }
    verify_blobs(point, blobs)
}

fn verify_blobs(point: &Point, blobs: BTreeMap<String, BTreeSet<&str>>) -> Result<()> {
    let mut child = command(point)?.args([OsStr::new("cat-file"), OsStr::new("--batch")])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|_| LOST)?;
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    // Write one id and drain its response before the next id. Neither pipe can fill while both sides write.
    let result = (|| {
        for (oid, expected) in blobs {
            writeln!(input, "{oid}").map_err(|_| LOST)?;
            let mut header = String::new();
            output.read_line(&mut header).map_err(|_| MISSING)?;
            let mut fields = header.split_ascii_whitespace();
            if fields.next() != Some(&oid) || fields.next() != Some("blob") {
                return Err(MISSING);
            }
            let length = fields.next().and_then(|s| s.parse::<u64>().ok()).ok_or(MISSING)?;
            let mut data = Vec::new();
            (&mut output).take(length).read_to_end(&mut data).map_err(|_| MISSING)?;
            let mut newline = [0];
            if data.len() as u64 != length || output.read_exact(&mut newline).is_err() || newline != [b'\n'] {
                return Err(Error::Unavailable("历史来源不可用：文件对象不完整。"));
            }
            if expected.len() != 1 {
                return Err(Error::Message("快照内容校验失败"));
            }
            verified(data, expected.first().unwrap())?;
        }
        Ok(())
    })();
    drop(input);
    drop(output);
    let status = child.wait().map_err(|_| LOST)?;
    result?;
    if status.success() { Ok(()) } else { Err(LOST) }
}
