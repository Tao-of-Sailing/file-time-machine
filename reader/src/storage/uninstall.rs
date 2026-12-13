//! Local v1 stores only. There is no path parameter for deletion. In particular,
//! a Book opened from a user-selected directory never becomes a deletion root.
use super::{checked_history, exclusive, open_root, policy, project, project_ids};
use crate::fs_at::{self, Dir, FileInfo, Kind};
use crate::store::{hex, read_file, sha256, Error, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const BUSY: Error = Error::Message("历史正在读写或任务尚未结束。请等保存完成，关闭其他审阅窗口后重试。");
const UNKNOWN: Error = Error::Message("本机库中有无法确认归属的文件、导出或链接。请先核对并移出自备文件。");
const CHANGED: Error = Error::Message("本机历史已经变化，请重新核对卸载范围。");
const OUTSIDE: Error = Error::Message("请选择工程、应用和历史库之外的普通文件夹。");
const BACKUP: Error = Error::Message("备份写入或回读校验失败。已停止操作，请检查备份位置和可用空间。");

/// Held from revalidation until all changes complete, in the same lock order
/// as automatic recording. An enabled but idle project is safe to disconnect.
pub struct Records(Option<Dir>);

impl Records {
    pub fn lock() -> Result<Self> {
        let root = open_root(false)?;
        if let Some(root) = &root {
            fs_at::try_exclusive(root).map_err(|_| BUSY)?;
            for id in project_ids(root)? {
                let store = project(root, &id)?;
                fs_at::try_exclusive(&store.objects).map_err(|_| BUSY)?;
                if crate::recording::unfinished(&store)? {
                    return Err(BUSY);
                }
            }
        }
        Ok(Self(root))
    }

    fn scan(&self) -> Result<Inventory> {
        let mut data = Inventory::default();
        let Some(root) = &self.0 else {
            if open_root(false)?.is_some() {
                return Err(CHANGED);
            }
            return Ok(data);
        };
        if fs_at::identity(&open_root(false)?.ok_or(CHANGED)?)? != fs_at::identity(root)? {
            return Err(CHANGED);
        }
        let entries = fs_at::names(root)?;
        if entries.iter().any(|n| n == ".git") {
            return Err(UNKNOWN);
        }
        if entries.iter().any(|n| n == "storage-policy.json") {
            policy::Settings::load(root)?;
            data.add(root, "", vec!["storage-policy.json".into()])?;
        }
        // Siblings such as manual backups do not belong to this inventory.
        for id in entries.into_iter().filter(|n| hex(n, 64)) {
            let dir = fs_at::dir_at(root, &id)?;
            let store = project(root, &id)?;
            fs_at::try_exclusive(&store.objects).map_err(|_| BUSY)?;
            if let Some(exports) = &store.exports {
                fs_at::try_exclusive(exports).map_err(|_| BUSY)?;
            }
            if fs_at::names(&dir)?
                .iter()
                .any(|s| !matches!(s.as_str(), "format" | "checkpoints" | "objects" | "exports"))
            {
                return Err(UNKNOWN);
            }
            let history = checked_history(&store, &id)?;
            let source = &history.points.first().ok_or(UNKNOWN)?.source;
            crate::book::ensure_external(&store)?;
            if crate::recording::unfinished(&store)? {
                return Err(BUSY);
            }
            data.sources.push(PathBuf::from(source));
            data.rounds += history.rows.len();
            let objects = fs_at::names(&store.objects)?;
            if !objects.iter().all(|n| hex(n, 64))
                || history
                    .points
                    .iter()
                    .filter(|p| p.git.is_none())
                    .flat_map(|p| p.files.values())
                    .any(|f| objects.binary_search(&f.sha256).is_err())
            {
                return Err(UNKNOWN);
            }
            let points = fs_at::names(&store.checkpoints)?;
            if points.len() != history.points.len() {
                return Err(UNKNOWN);
            }
            data.add(&dir, &id, vec!["format".into()])?;
            if let Some(exports) = &store.exports {
                let names = fs_at::names(exports)?;
                for name in &names {
                    match name.as_str() {
                        "recording.json" | "rounds.json" => (),
                        "title-overrides.json" => {
                            crate::titles::load(&store)?;
                        }
                        _ => {
                            let digest = name
                                .strip_prefix("move-")
                                .and_then(|s| s.strip_suffix(".json"))
                                .ok_or(UNKNOWN)?;
                            if !hex(digest, 64) || sha256(&read_file(exports, name)?) != digest {
                                return Err(UNKNOWN);
                            }
                        }
                    }
                }
                data.add(exports, &format!("{id}/exports"), names)?;
            }
            data.add(&store.checkpoints, &format!("{id}/checkpoints"), points)?;
            data.add(&store.objects, &format!("{id}/objects"), objects)?;
        }
        Ok(data)
    }

    pub fn summary(&self) -> Result<Value> {
        Ok(self.scan()?.summary())
    }

    /// Validate all payload hashes, even when the user chooses no backup.
    /// A successful export is a new, independently readable copy, never a link.
    pub fn prepare(&self, expected: &Value, destination: Option<&Path>) -> Result<Purge<'_>> {
        let data = self.scan()?;
        if data.summary() != *expected {
            return Err(CHANGED);
        }
        let copy = if let Some(parent) = destination {
            let dir = fs_at::open_dir(parent).map_err(|_| OUTSIDE)?;
            if !parent.is_absolute()
                || !fs_at::same_location(parent, &parent.canonicalize()?)
                || self.0.as_ref().is_some_and(|r| {
                    fs_at::identity(r)
                        .and_then(|id| fs_at::ancestor(&dir, id))
                        .unwrap_or(true)
                })
                || parent.ancestors().any(|p| {
                    p.file_name()
                        .is_some_and(|n| n == ".git" || n == "FileTimeMachinePlugin" || n == "文件时光机.app")
                        || p.join(".git").symlink_metadata().is_ok()
                })
            {
                return Err(OUTSIDE);
            }
            for source in &data.sources {
                if parent.starts_with(source)
                    || source.is_dir() && fs_at::ancestor(&dir, fs_at::identity(&fs_at::open_dir(source)?)?)?
                {
                    return Err(OUTSIDE);
                }
            }
            if fs_at::free_bytes(&dir)? < data.bytes {
                return Err(BACKUP);
            }
            let name = format!(
                "文件时光机备份-{}-{}",
                chrono::Utc::now().format("%Y%m%d-%H%M%S"),
                &uuid::Uuid::new_v4().simple().to_string()[..8]
            );
            fs_at::new_dir_at(&dir, &name).map_err(|_| BACKUP)?;
            let backup = fs_at::dir_at(&dir, &name).map_err(|_| BACKUP)?;
            fs_at::check_writable_storage(&backup).map_err(|_| BACKUP)?;
            Some((backup, parent.join(name)))
        } else {
            None
        };
        let mut verified = Vec::new();
        if let Some(root) = &self.0 {
            for group in &data.groups {
                if !group.path.is_empty() {
                    let (parent, name) = group.parent(root)?;
                    fs_at::removable(&parent, name).map_err(|_| BUSY)?;
                }
                let dir = group.open(root)?;
                let dest = copy
                    .as_ref()
                    .map(|(to, _)| group.create(to))
                    .transpose()
                    .map_err(|_| BACKUP)?;
                for (name, meta) in &group.files {
                    fs_at::removable(&dir, name).map_err(|_| BUSY)?;
                    let file = fs_at::read_at(&dir, name)?;
                    if &fs_at::file_info(&file)? != meta {
                        return Err(CHANGED);
                    }
                    let mut out = dest
                        .as_ref()
                        .map(|to| fs_at::create_at(to, name))
                        .transpose()
                        .map_err(|_| BACKUP)?;
                    let hash = digest(file, out.as_mut()).map_err(|_| BACKUP)?;
                    if group.path.ends_with("/objects") && name != &hash {
                        return Err(Error::Message("本机原文校验失败，已停止卸载。"));
                    }
                    if let Some(to) = &dest {
                        drop(out);
                        if digest(fs_at::read_at(to, name)?, None).map_err(|_| BACKUP)? != hash {
                            return Err(BACKUP);
                        }
                        verified.push(fs_at::stat_at(to, name)?);
                    }
                }
            }
        }
        Ok(Purge {
            records: self,
            data,
            verified,
            backup: copy.map(|(_, p)| p),
        })
    }
}

fn digest(mut file: std::fs::File, mut copy: Option<&mut std::fs::File>) -> io::Result<String> {
    let mut hash = Sha256::new();
    let mut block = [0; 65536];
    loop {
        let n = file.read(&mut block)?;
        if n == 0 {
            break;
        }
        hash.update(&block[..n]);
        if let Some(out) = &mut copy {
            out.write_all(&block[..n])?;
        }
    }
    if let Some(out) = copy {
        out.sync_all()?;
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Default)]
struct Inventory {
    groups: Vec<Group>,
    sources: Vec<PathBuf>,
    rounds: usize,
    bytes: u64,
    freed: u64,
    unknown: bool,
    hash: Sha256,
}
impl Inventory {
    fn add(&mut self, dir: &Dir, path: &str, names: Vec<String>) -> Result<()> {
        fs_at::check_writable_storage(dir)?;
        let id = fs_at::identity(dir)?;
        self.hash.update(format!("{path}:{id:?}"));
        let mut files = vec![];
        for name in names {
            let info = fs_at::stat_at(dir, &name)?;
            if info.kind != Kind::File || info.links != 1 {
                return Err(UNKNOWN);
            }
            self.hash.update(format!(
                "{name}:{:?}:{:?}:{:?}:{}",
                info.identity, info.modified, info.changed, info.size
            ));
            let size = fs_at::allocated(dir, &name)?;
            self.bytes += info.size;
            match exclusive(dir, &name, size) {
                Some(n) => self.freed += n,
                None => self.unknown = true,
            }
            files.push((name, info));
        }
        self.groups.push(Group {
            path: path.into(),
            id,
            files,
        });
        Ok(())
    }
    fn summary(&self) -> Value {
        json!({"projects":self.sources.len(),"rounds":self.rounds,"bytes":self.bytes,
            "freed":self.freed,"lower_bound":self.unknown,
            "token":sha256(&self.hash.clone().finalize())})
    }
}

struct Group {
    path: String,
    id: (u64, u64),
    files: Vec<(String, FileInfo)>,
}
fn at(root: &Dir, path: &str) -> Result<Dir> {
    let mut dir = fs_at::dir_at(root, ".")?;
    for part in path.split('/').filter(|s| !s.is_empty()) {
        dir = fs_at::dir_at(&dir, part)?;
    }
    Ok(dir)
}
impl Group {
    fn open(&self, root: &Dir) -> Result<Dir> {
        let dir = at(root, &self.path)?;
        if fs_at::identity(&dir)? != self.id {
            return Err(CHANGED);
        }
        Ok(dir)
    }
    fn parent(&self, root: &Dir) -> Result<(Dir, &str)> {
        let (base, name) = self.path.rsplit_once('/').unwrap_or(("", &self.path));
        Ok((at(root, base)?, name))
    }
    fn create(&self, root: &Dir) -> Result<Dir> {
        if !self.path.is_empty() {
            let (dir, name) = self.parent(root)?;
            fs_at::new_dir_at(&dir, name)?;
        }
        at(root, &self.path)
    }
}

pub struct Purge<'a> {
    records: &'a Records,
    data: Inventory,
    verified: Vec<FileInfo>,
    pub backup: Option<PathBuf>,
}
impl Purge<'_> {
    // A slow client disconnect may outlive the destination volume.
    fn verify_backup(&self) -> Result<()> {
        if let Some(path) = &self.backup {
            if !fs_at::same_location(path, &path.canonicalize()?) {
                return Err(BACKUP);
            }
            let root = fs_at::open_dir(path)?;
            let mut verified = self.verified.iter();
            for group in &self.data.groups {
                let dir = at(&root, &group.path)?;
                for (name, _) in &group.files {
                    if Some(&fs_at::stat_at(&dir, name)?) != verified.next() {
                        return Err(BACKUP);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn recheck(&self) -> Result<()> {
        self.verify_backup().map_err(|_| BACKUP)?;
        if self.records.summary()? != self.data.summary() {
            return Err(CHANGED);
        }
        Ok(())
    }

    pub fn remove(self) -> Result<()> {
        self.recheck()?;
        let Some(root) = &self.records.0 else {
            return Ok(());
        };
        // Only remove individual verified names. Never walk into a new child,
        // remove a manual export, or use recursive deletion on a records root.
        for group in self.data.groups.iter().rev() {
            let dir = group.open(root)?;
            if !group.path.is_empty() {
                fs_at::try_exclusive(&dir).map_err(|_| BUSY)?;
            }
            for (name, info) in &group.files {
                if &fs_at::stat_at(&dir, name)? != info {
                    return Err(CHANGED);
                }
                fs_at::unlink_at(&dir, name)?;
            }
            drop(dir);
            if !group.path.is_empty() {
                let (dir, name) = group.parent(root)?;
                if fs_at::stat_at(&dir, name)?.identity != group.id {
                    return Err(CHANGED);
                }
                fs_at::rmdir_at(&dir, name)?;
            }
        }
        if self.records.summary()?["bytes"] != 0 {
            return Err(CHANGED);
        }
        Ok(())
    }
}
