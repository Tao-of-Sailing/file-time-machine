use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use crate::fs_at::{self, Dir};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug)]
pub enum Error {
    Message(&'static str),
    Unavailable(&'static str),
    Changed(String),
    Io(io::Error),
    Disconnected,
}
impl Error {
    pub fn message(&self) -> &str {
        match self {
            Self::Message(text) | Self::Unavailable(text) => text,
            Self::Changed(path) => path,
            Self::Io(_) => "无法读取此记录",
            Self::Disconnected => "面板已断开",
        }
    }
}
impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub(crate) fn read_file(dir: &Dir, name: &str) -> Result<Vec<u8>> {
    let mut file = fs_at::read_at(dir, name)?;
    if !file.metadata()?.is_file() {
        return Err(Error::Message("存储条目必须是普通文件"));
    }
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    Ok(data)
}

pub fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|_| Error::Message("无法读取此记录"))
}

pub fn hex(value: &str, bytes: usize) -> bool {
    value.len() == bytes && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn sha256(data: &[u8]) -> String {
    const HEX: &[u8] = b"0123456789abcdef";
    Sha256::digest(data).iter().flat_map(|&b| [HEX[(b >> 4) as usize] as char, HEX[(b & 15) as usize] as char]).collect()
}

pub fn verified(data: Vec<u8>, digest: &str) -> Result<Vec<u8>> {
    if sha256(&data) != digest {
        return Err(Error::Message("快照内容校验失败"));
    }
    Ok(data)
}

pub struct Store {
    pub path: PathBuf,
    pub(crate) checkpoints: Dir,
    pub(crate) objects: Dir,
    pub(crate) exports: Option<Dir>,
}
impl Store {
    pub fn open(path: PathBuf) -> Result<Self> {
        let dir = fs_at::open_dir(&path)?;
        Self::from_root(path, &dir)
    }

    pub(crate) fn from_root(path: PathBuf, dir: &Dir) -> Result<Self> {
        if read_file(dir, "format")? != b"file-time-machine-1\n" {
            return Err(Error::Message("不是程序创建的快照目录"));
        }
        let checkpoints = fs_at::dir_at(dir, "checkpoints")?;
        let objects = fs_at::dir_at(dir, "objects")?;
        let exports = match fs_at::dir_at(dir, "exports") {
            Ok(file) => Some(file),
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        Ok(Self { path, checkpoints, objects, exports })
    }

    pub fn points(&self) -> Result<Vec<Point>> {
        let mut points = Vec::new();
        for name in fs_at::entries(&self.checkpoints, |n| n.ends_with(b".json"))? {
            let Some(id) = name.strip_suffix(".json") else { continue };
            if !hex(id, 32) {
                return Err(Error::Message("无法读取此记录"));
            }
            points.push(self.point(id)?);
        }
        points.sort_by(|a, b| a.captured_at.cmp(&b.captured_at));
        Ok(points)
    }

    pub fn point(&self, id: &str) -> Result<Point> {
        Ok(self.point_with_size(id)?.0)
    }

    pub(crate) fn point_with_size(&self, id: &str) -> Result<(Point, u64)> {
        if !hex(id, 32) {
            return Err(Error::Message("无法读取此记录"));
        }
        let bytes = read_file(&self.checkpoints, &format!("{id}.json"))?;
        let point: Point = decode(&bytes)?;
        if point.id != id || point.schema != 1 || point.files.keys().any(|path| !is_relative(path)) {
            return Err(Error::Message("快照清单无效"));
        }
        Ok((point, bytes.len() as u64))
    }

    pub fn object(&self, digest: &str) -> Result<Vec<u8>> {
        if !hex(digest, 64) {
            return Err(Error::Message("无效的内容散列"));
        }
        verified(read_file(&self.objects, digest)?, digest)
    }

    pub fn export(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let Some(dir) = &self.exports else { return Ok(None) };
        match read_file(dir, name) {
            Ok(data) => Ok(Some(data)),
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

pub fn is_relative(path: &str) -> bool {
    !path.contains('\0') && path.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}
pub fn parents(path: &str) -> impl Iterator<Item = &str> {
    path.rmatch_indices('/').map(move |(idx, _)| &path[..idx])
}
pub fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

#[derive(Deserialize, serde::Serialize, PartialEq)]
pub struct Entry {
    pub sha256: String,
    pub size: u64,
}

#[derive(Deserialize, serde::Serialize)]
pub struct GitRef {
    pub repository: PathBuf,
    pub commit: String,
    pub prefix: String,
}

#[derive(Deserialize)]
pub struct Point {
    pub(crate) schema: u32,
    pub id: String,
    pub source: String,
    pub captured_at: String,
    pub files: BTreeMap<String, Entry>,
    pub git: Option<GitRef>,
    pub include: Option<Vec<String>>,
    #[serde(default)]
    pub auto: bool,
    #[serde(default)]
    pub visible_only: bool,
    #[serde(default)]
    pub skipped: Vec<String>,
    #[serde(default)]
    pub skip_reasons: BTreeMap<String, String>,
}

impl Point {
    pub fn scope(&self) -> (&str, &[String], bool, bool) {
        (&self.source, self.include.as_deref().unwrap_or_default(), self.auto, !self.auto && self.visible_only)
    }

}

pub fn same_location(path: &Path, resolved: &Path) -> bool {
    fs_at::same_location(path, resolved)
}
