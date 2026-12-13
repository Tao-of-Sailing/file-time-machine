use crate::fs_at::{self, ancestor, create_at, dir_at, identity, mkdir_at, names, read_at, unlink_at, Dir};
use crate::store::{read_file, Error, Result, Store};
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

const FORMAT: &[u8] = b"file-time-machine-1\n";
const INIT: &str = ".ftm-initialize";
const INIT_DATA: &[u8] = b"";
const FORMAT_TEMP: &str = ".ftm-format.tmp";
const PARTS: [&str; 3] = ["objects", "checkpoints", "exports"];

fn publish_at(dir: &Dir, temp: &str, dest: &str, write: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    let mut file = create_at(dir, temp)?;
    let result = (|| {
        write(&mut file)?;
        drop(file);
        fs_at::publish_new(dir, temp, dest)
    })();
    let cleanup = unlink_at(dir, temp);
    result.and(cleanup)
}

pub fn publish(dir: &Dir, dest: &str, data: &[u8]) -> Result<()> {
    publish_at(dir, &format!("{}.tmp", Uuid::new_v4().simple()), dest, |file| Ok(file.write_all(data)?))
}

pub fn publish_manifest(dir: &Dir, dest: &str, value: &impl serde::Serialize) -> Result<()> {
    publish_at(dir, &format!("{}.tmp", Uuid::new_v4().simple()), dest, |file| {
        write_json(file, value)
    })
}

fn write_json(file: &mut File, value: &impl serde::Serialize) -> Result<()> {
    let mut writer = BufWriter::with_capacity(32 * 1024, file);
    serde_json::to_writer(&mut writer, value).map_err(|error| match error.io_error_kind() {
        Some(kind) => Error::Io(io::Error::new(kind, error)),
        None => Error::Message("无法编码记录"),
    })?;
    writer.flush()?;
    Ok(())
}

// The caller holds the records lock. Publish mutable metadata only after closing the temporary file.
pub(crate) fn replace_json(dir: &Dir, dest: &str, value: &impl serde::Serialize) -> Result<()> {
    let temp = format!("{}.tmp", Uuid::new_v4().simple());
    let mut file = create_at(dir, &temp)?;
    let result = (|| {
        write_json(&mut file, value)?;
        drop(file);
        fs_at::replace(dir, &temp, dest)
    })();
    if result.is_err() {
        let _ = unlink_at(dir, &temp);
    }
    result
}

pub(crate) fn lock(dir: &Dir) -> Result<()> {
    fs_at::lock(dir, true, None)
}

fn read_object(store: &Store, digest: &str, expected: usize) -> Result<Vec<u8>> {
    let file = read_at(&store.objects, digest)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() != expected as u64 {
        return Err(Error::Message("存储对象损坏"));
    }
    let mut data = Vec::with_capacity(expected);
    file.take(expected as u64 + 1).read_to_end(&mut data)?;
    Ok(data)
}

pub fn store_object(store: &Store, digest: &str, data: &[u8], _base: Option<&str>) -> Result<u64> {
    let existing = match read_object(store, digest, data.len()) {
        Ok(bytes) => bytes,
        Err(Error::Io(err)) if err.kind() == io::ErrorKind::NotFound => {
            // Space optimizations are filesystem hints only. This is always
            // a regular, independently readable v1 object with the same SHA.
            #[cfg(target_os = "macos")]
            if let Some(base) =
                _base.filter(|s| data.len() >= 131072 && crate::store::hex(s, 64) && *s != digest)
            {
                if let Ok(Some(read)) = fs_at::clone_version(&store.objects, base, digest, data) {
                    return Ok(read);
                }
            }
            let temporary = format!("{}.tmp", Uuid::new_v4().simple());
            match publish_at(&store.objects, &temporary, digest, |file| {
                #[cfg(windows)]
                if data.len() >= 131072 && std::str::from_utf8(data).is_ok() {
                    fs_at::compress_text(file);
                }
                Ok(file.write_all(data)?)
            }) {
                Ok(()) => return Ok(0),
                Err(Error::Io(err)) if err.kind() == io::ErrorKind::AlreadyExists => {}
                Err(err) => return Err(err),
            }
            read_object(store, digest, data.len())?
        }
        Err(err) => return Err(err),
    };
    if existing != data {
        return Err(Error::Message("存储对象损坏"));
    }
    Ok(existing.len() as u64)
}

fn initialize(root: &Dir) -> Result<()> {
    let entries = names(root)?;
    if entries.is_empty() {
        // The empty marker is complete as soon as its exclusive create succeeds.
        drop(create_at(root, INIT)?);
    } else if read_file(root, INIT).ok().as_deref() != Some(INIT_DATA)
        || entries.iter().any(|n| !PARTS.contains(&n.as_str()) && !matches!(n.as_str(), INIT | FORMAT_TEMP))
    {
        return Err(Error::Message("外置历史库必须已初始化或为空"));
    }
    for part in PARTS {
        mkdir_at(root, part)?;
        let dir = dir_at(root, part)?;
        if !names(&dir)?.is_empty() {
            return Err(Error::Message("未初始化的外置历史库包含文件"));
        }
    }
    unlink_at(root, FORMAT_TEMP)?;
    publish_at(root, FORMAT_TEMP, "format", |file| Ok(file.write_all(FORMAT)?))?;
    unlink_at(root, INIT)
}

pub(crate) fn overlap(a: &Path, b: &Path) -> Result<bool> {
    let open = |path: &Path| fs_at::open_dir(path);
    let (a, b) = (open(a)?, open(b)?);
    Ok(ancestor(&a, identity(&b)?)? || ancestor(&b, identity(&a)?)?)
}

pub fn open(source: &Path, source_dir: &Dir, path: &Path) -> Result<Store> {
    let leaf = path.file_name().and_then(|n| n.to_str()).ok_or(Error::Message("外置历史库路径无效"))?;
    let parent = fs_at::source_path(path.parent().filter(|dir| !dir.as_os_str().is_empty()).unwrap_or(Path::new(".")))?;
    let path: PathBuf = parent.join(leaf);
    if path.starts_with(source) || source.starts_with(&path) {
        return Err(Error::Message("快照目录与被审阅目录不能互相包含"));
    }
    let parent = fs_at::open_dir(&parent)?;
    if ancestor(&parent, identity(source_dir)?)? {
        return Err(Error::Message("快照目录与被审阅目录不能互相包含"));
    }
    mkdir_at(&parent, leaf)?;
    let root = dir_at(&parent, leaf)?;
    if ancestor(source_dir, identity(&root)?)? {
        return Err(Error::Message("快照目录与被审阅目录不能互相包含"));
    }
    fs_at::check_writable_storage(&root)?;
    lock(&root)?;
    match read_file(&root, "format") {
        Ok(data) if data == FORMAT => {}
        Ok(_) => return Err(Error::Message("不是程序创建的快照目录")),
        Err(Error::Io(err)) if err.kind() == io::ErrorKind::NotFound => initialize(&root)?,
        Err(err) => return Err(err),
    }
    let mut store = Store::from_root(path, &root)?;
    if store.exports.is_none() {
        // This is an already validated library from before exports existed.
        mkdir_at(&root, "exports")?;
        store.exports = Some(dir_at(&root, "exports")?);
    }
    fs_at::unlock(&root)?;
    Ok(store)
}
