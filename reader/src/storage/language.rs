//! The user's display preference is independent of projects and recording.
//! Read without creating anything, including in a panel with no project.
use super::installation::directory;
use crate::fs_at::{self, Dir, Kind};
use crate::publish;
use crate::store::{Error, Result};
use std::{
    io::{self, Read},
    path::PathBuf,
};

pub const FILE: &str = "ui-language.json";
const PARENT: &str = "FileTimeMachinePlugin";
const INVALID: Error = Error::Message("无法保存界面语言，请检查应用偏好文件。");

fn base() -> Result<PathBuf> {
    Ok(fs_at::records_root()?.with_file_name(PARENT))
}

fn load(dir: &Dir) -> Result<&'static str> {
    let meta = fs_at::stat_at(dir, FILE)?;
    if meta.kind != Kind::File || meta.links != 1 || meta.size > 7 {
        return Err(INVALID);
    }
    let mut bytes = Vec::new();
    let file = fs_at::read_at(dir, FILE)?;
    if fs_at::file_info(&file)? != meta {
        return Err(INVALID);
    }
    file.take(8).read_to_end(&mut bytes)?;
    match bytes.as_slice() {
        b"\"en\"" => Ok("en"),
        b"\"zh-CN\"" => Ok("zh-CN"),
        _ => Err(INVALID),
    }
}

pub fn current() -> &'static str {
    base()
        .and_then(|path| directory(&path))
        .and_then(|dir| load(&dir))
        .unwrap_or("zh-CN")
}

pub fn set(value: &str) -> Result<()> {
    if !matches!(value, "zh-CN" | "en") {
        return Err(Error::Message("不支持此界面语言。"));
    }
    let path = base()?;
    let parent = directory(path.parent().ok_or(INVALID)?)?;
    fs_at::mkdir_at(&parent, PARENT)?;
    let dir = fs_at::dir_at(&parent, PARENT)?;
    fs_at::check_writable_storage(&dir)?;
    publish::lock(&dir)?;
    match load(&dir) {
        Ok(existing) if existing == value => return Ok(()),
        Ok(_) => {}
        Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => {}
        _ => return Err(INVALID),
    }
    publish::replace_json(&dir, FILE, &value).map_err(|_| INVALID)
}
