//! Small boundary for the native uninstaller. Keep each operation relative
//! to a pinned directory. No methods here are exposed by a transport.
use crate::fs_at::{self, Dir, FileInfo, Kind};
use crate::store::{sha256, Error, Result};
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

const UNSAFE: Error = Error::Message("安装路径有链接、特殊文件或未确认的内容。已保留原文件。");
const CHANGED: Error = Error::Message("安装内容已变化，请重新检查。");

pub(super) fn directory(path: &Path) -> Result<Dir> {
    if !path.is_absolute()
        || path
            .components()
            .any(|s| s.as_os_str().eq_ignore_ascii_case(".git") || s == std::path::Component::ParentDir)
    {
        return Err(UNSAFE);
    }
    #[cfg(unix)]
    {
        let mut dir = fs_at::open_dir(Path::new("/"))?;
        for name in path.components().skip(1) {
            dir = fs_at::dir_at(&dir, name.as_os_str().to_str().ok_or(UNSAFE)?)?;
        }
        Ok(dir)
    }
    #[cfg(windows)]
    fs_at::open_dir(path)
}

fn target(path: &Path) -> Result<(Dir, &str)> {
    let parent = directory(path.parent().ok_or(UNSAFE)?)?;
    let name = path.file_name().and_then(|s| s.to_str()).ok_or(UNSAFE)?;
    Ok((parent, name))
}

fn optional<T>(value: Result<T>) -> Result<Option<T>> {
    match value {
        Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        other => other.map(Some),
    }
}

pub fn items(path: &Path) -> Result<Option<Vec<String>>> {
    optional(directory(path).and_then(|d| fs_at::names(&d)))
}

pub fn empty(path: &Path) -> Result<()> {
    let (dir, name) = target(path)?;
    fs_at::rmdir_at(&dir, name)
}

fn open(path: &Path) -> Result<(File, FileInfo)> {
    let (dir, name) = target(path)?;
    let meta = fs_at::stat_at(&dir, name)?;
    if meta.kind != Kind::File || meta.links != 1 || meta.size > 128 * 1024 * 1024 {
        return Err(UNSAFE);
    }
    let file = fs_at::read_at(&dir, name)?;
    if fs_at::file_info(&file)? != meta {
        return Err(CHANGED);
    }
    Ok((file, meta))
}

pub fn bytes(path: &Path) -> Result<Option<Vec<u8>>> {
    let Some((file, meta)) = optional(open(path))? else {
        return Ok(None);
    };
    let mut data = Vec::new();
    file.take(meta.size + 1).read_to_end(&mut data)?;
    if data.len() as u64 != meta.size {
        return Err(CHANGED);
    }
    Ok(Some(data))
}

pub fn idle(path: &Path) -> Result<bool> {
    let (file, _) = open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(std::fs::TryLockError::WouldBlock) => Ok(false),
        Err(_) => Err(UNSAFE),
    }
}

pub fn preflight(path: &Path) -> Result<()> {
    let (dir, name) = target(path)?;
    fs_at::removable(&dir, name)
}

pub fn reclaimable(path: &Path) -> Result<Option<u64>> {
    let (dir, name) = target(path)?;
    Ok(super::exclusive(&dir, name, fs_at::allocated(&dir, name)?))
}

pub fn remove(path: &Path, expected: &str) -> Result<()> {
    let (dir, name) = target(path)?;
    let (mut file, info) = open(path)?;
    let mut data = Vec::new();
    (&mut file).take(info.size + 1).read_to_end(&mut data)?;
    if sha256(&data) != expected || fs_at::stat_at(&dir, name)? != info {
        return Err(CHANGED);
    }
    drop(file);
    fs_at::unlink_at(&dir, name)
}

pub fn update_marketplace(path: &Path, before: &serde_json::Value, after: &serde_json::Value) -> Result<()> {
    let (dir, name) = target(path)?;
    if name != "marketplace.json"
        || before["name"] != "file-time-machine-local"
        || before["name"] != after["name"]
        || serde_json::from_slice::<serde_json::Value>(&bytes(path)?.ok_or(CHANGED)?)
            .ok()
            .as_ref()
            != Some(before)
    {
        return Err(CHANGED);
    }
    crate::publish::replace_json(&dir, name, after)
}
