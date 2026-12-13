use crate::filters::{conditional, excluded, sensitive};
use crate::publish;
use crate::storage::Budget;
use crate::fs_at::{self, dir_at, file_info, names, read_at, stat_at, Dir, FileInfo, Kind};
use crate::store::{hex, is_relative, sha256, Entry, Error, GitRef, Point, Result, Store};
use chrono::{SecondsFormat, Utc};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};
use std::path::Path;
use uuid::Uuid;

const MAX_BYTES: u64 = 50_000_000;
type Files = BTreeMap<String, Entry>;
type Skipped = BTreeMap<String, String>;

#[derive(Default, Serialize)]
pub struct Stats {
    pub source_read_bytes: u64,
    pub object_read_bytes: u64,
    pub previous_manifest_bytes: u64,
}

#[derive(Serialize)]
struct Manifest<'a> {
    schema: u32,
    id: &'a str,
    source: &'a Path,
    captured_at: String,
    attribution: &'static str,
    files: &'a Files,
    skipped: Vec<&'a str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    auto: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    skip_reasons: Option<&'a Skipped>,
    include: Option<&'a [String]>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    visible_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    git: Option<GitRef>,
}

#[derive(Default)]
pub(crate) struct ManualScope {
    pub include: Option<Vec<String>>,
    pub visible_only: bool,
}

impl ManualScope {
    pub fn new(mut include: Option<Vec<String>>, visible_only: bool) -> Result<Self> {
        if let Some(paths) = &mut include {
            if paths.is_empty() || paths.iter().any(|path| !is_relative(path) || path.split('/').any(|p| p.starts_with('.'))) {
                return Err(Error::Message("取样路径必须是非隐藏的相对文件路径"));
            }
            paths.sort();
            paths.dedup();
        }
        Ok(Self { include, visible_only })
    }
}

pub fn snapshot(source: &Path, destination: &Path, reuse: Option<&str>, id: Option<&str>) -> Result<(String, Stats)> {
    let (id, stats, _) = capture(source, destination, reuse, id, None, false)?;
    Ok((id, stats))
}

pub(crate) fn snapshot_with_skips(source: &Path, destination: &Path, reuse: Option<&str>, id: Option<&str>) -> Result<(String, Stats, Skipped)> {
    capture(source, destination, reuse, id, None, true)
}

pub(crate) fn manual(source: &Path, destination: &Path, id: Option<&str>, scope: &ManualScope) -> Result<String> {
    capture(source, destination, None, id, Some(scope), false).map(|(id, _, _)| id)
}

fn capture(source: &Path, destination: &Path, reuse: Option<&str>, id: Option<&str>, scope: Option<&ManualScope>, managed: bool) -> Result<(String, Stats, Skipped)> {
    if id.is_some_and(|value| !hex(value, 32)) || reuse.is_some_and(|value| !hex(value, 32)) {
        return Err(Error::Message("检查点编号必须为 32 位小写十六进制"));
    }
    let source = fs_at::source_path(source)?;
    let directory = fs_at::open_dir(&source)?;
    let store = publish::open(&source, &directory, destination)?;
    // No collection of orphan objects between object publication and its manifest.
    fs_at::lock(&store.objects, false, None)?;
    let mut scan = Scan { budget: managed.then(|| Budget::load(&store)).transpose()?, ..Default::default() };
    if let Some(reuse) = reuse {
        let (point, bytes) = store.point_with_size(reuse)?;
        if !point.auto || Path::new(&point.source) != source || point.include.as_ref().is_some_and(|paths| !paths.is_empty()) {
            return Err(Error::Message("无法复用另一工程或取样范围的检查点"));
        }
        scan.stats.previous_manifest_bytes = bytes;
        scan.previous = Some(point);
    }
    scan.walk(&directory, "", &store, scope)?;
    if let Some(point) = scan.previous {
        if point.files == scan.files
            && scan.skipped.iter().all(|(path, reason)| {
                let old = point.skip_reasons.get(path).and_then(|v| crate::storage::info_size(v));
                old == crate::storage::info_size(reason)
            })
            && active_skips(point.skipped.iter()) == active_skips(scan.skipped.keys()) {
            return Ok((point.id, scan.stats, scan.skipped));
        }
    }
    let id = id.map(str::to_owned).unwrap_or_else(|| Uuid::new_v4().simple().to_string());
    let captured_at = Utc::now().to_rfc3339_opts(SecondsFormat::Micros, false);
    let include = scope.and_then(|mode| mode.include.as_deref());
    let visible_only = scope.is_some_and(|mode| mode.visible_only);
    let git = if scope.is_some() {
        let point = Point {
            schema: 1, id: id.clone(), source: source.to_string_lossy().into_owned(), captured_at: captured_at.clone(),
            auto: false, visible_only, include: include.map(<[String]>::to_vec),
            files: std::mem::take(&mut scan.files), skipped: Vec::new(), skip_reasons: BTreeMap::new(), git: None,
        };
        let (files, git) = crate::git::matching_commit(&source, point);
        scan.files = files;
        if git.is_none() {
            for (digest, data) in &scan.contents {
                scan.stats.object_read_bytes += publish::store_object(&store, digest, data, None)?;
            }
        }
        git
    } else { None };
    let manifest = Manifest {
        schema: 1, source: &source, id: &id,
        captured_at,
        attribution: "未知", files: &scan.files, skipped: scan.skipped.keys().map(String::as_str).collect(),
        auto: scope.is_none(), skip_reasons: scope.is_none().then_some(&scan.skipped), include, visible_only, git,
    };
    match publish::publish_manifest(&store.checkpoints, &format!("{id}.json"), &manifest) {
        Err(Error::Io(err)) if err.kind() == io::ErrorKind::AlreadyExists => {
            return Err(Error::Message("检查点编号已发布，无法覆盖"));
        }
        result => result?,
    }
    Ok((id, scan.stats, scan.skipped))
}

fn active_skips<'a>(paths: impl Iterator<Item = &'a String>) -> BTreeSet<&'a str> {
    paths.filter(|path| conditional(path)).map(String::as_str).collect()
}

#[derive(Default)]
struct Scan {
    files: Files,
    previous: Option<Point>,
    contents: BTreeMap<String, Vec<u8>>,
    skipped: Skipped,
    budget: Option<Budget>,
    verified_objects: BTreeSet<String>,
    buffer: Vec<u8>,
    stats: Stats,
}

impl Scan {
    fn walk(&mut self, dir: &Dir, prefix: &str, store: &Store, scope: Option<&ManualScope>) -> Result<()> {
        for name in names(dir)? {
            let path = format!("{prefix}{name}");
            let subtree = format!("{path}/");
            let (auto, selected, descendants) = if let Some(scope) = scope {
                if name == ".git" || scope.visible_only && name.starts_with('.') { continue; }
                let (selected, descendants) = scope.include.as_ref().map(|files| (
                    files.binary_search(&path).is_ok(),
                    files.get(files.partition_point(|p| p < &subtree)).is_some_and(|p| p.starts_with(&subtree)),
                )).unwrap_or((false, true));
                if !selected && !descendants { continue; }
                (false, selected, descendants)
            } else { (true, false, true) };
            let meta = stat_at(dir, &name)?;
            let mode = meta.kind;
            if meta.hidden && (auto || scope.is_some_and(|scope| scope.visible_only)) {
                if auto { self.skipped.insert(path, "隐藏或私有内容".into()); }
                continue;
            }
            if let Some(reason) = auto.then(|| excluded(&name, mode == Kind::Directory)).flatten() {
                self.skipped.insert(path, reason.into());
            } else if mode == Kind::Directory {
                if selected { return Err(Error::Message("取样路径必须指向普通文件")); }
                let child = dir_at(dir, &name)?;
                if fs_at::identity(&child)? != meta.identity {
                    return Err(changed(&path));
                }
                self.walk(&child, &subtree, store, scope)?;
            } else if selected && mode != Kind::File || !auto && descendants && scope.is_some_and(|s| s.include.is_some()) && mode == Kind::Link {
                return Err(Error::Message("所选路径包含符号链接或特殊文件"));
            } else if !auto && !selected && scope.is_some_and(|s| s.include.is_some()) {
                continue;
            } else if mode != Kind::File || auto && meta.links > 1 {
                self.skipped.insert(path, if mode == Kind::Link && !auto { "符号链接" } else { "链接或特殊文件" }.into());
            } else {
                if let Some(budget) = &self.budget {
                    if let Some(reason) = budget.file_limit(meta.size)? {
                        self.skipped.insert(path, reason);
                        continue;
                    }
                } else if auto && meta.size > MAX_BYTES {
                    self.skipped.insert(path, "超过 50 MB".into());
                    continue;
                }
                self.file(dir, &name, path, &meta, store, auto)?;
            }
        }
        Ok(())
    }

    fn file(&mut self, dir: &Dir, name: &str, path: String, entry: &FileInfo, store: &Store, auto: bool) -> Result<()> {
        let mut file = read_at(dir, name)?;
        let before = file_info(&file)?;
        if before.kind != Kind::File || before != *entry {
            return Err(changed(&path));
        }
        self.buffer.clear();
        (&mut file).take(before.size + 1).read_to_end(&mut self.buffer)?;
        let after = file_info(&file)?;
        if self.buffer.len() as u64 != before.size || before != after
            || after != stat_at(dir, name)?
        {
            return Err(changed(&path));
        }
        self.stats.source_read_bytes += self.buffer.len() as u64;
        if let Some(reason) = auto.then(|| sensitive(&self.buffer)).flatten() {
            self.skipped.insert(path, reason.into());
            return Ok(());
        }
        let digest = sha256(&self.buffer);
        if auto && !self.verified_objects.contains(&digest) {
            if let Some(budget) = &mut self.budget {
                if matches!(stat_at(&store.objects,&digest),Err(Error::Io(e)) if e.kind()==io::ErrorKind::NotFound) {
                    if let Some(reason) = budget.charge(before.size,before.size)? {
                        self.skipped.insert(path,reason);
                        return Ok(());
                    }
                }
            }
            let base = self.previous.as_ref().and_then(|p| p.files.get(&path)).map(|file| file.sha256.as_str());
            self.stats.object_read_bytes += publish::store_object(store, &digest, &self.buffer, base)?;
            self.verified_objects.insert(digest.clone());
        }
        self.files.insert(path, Entry { sha256: digest.clone(), size: self.buffer.len() as u64 });
        if !auto {
            self.contents.entry(digest).or_insert_with(|| std::mem::take(&mut self.buffer));
        }
        Ok(())
    }
}

fn changed(path: &str) -> Error {
    Error::Changed(format!("采集期间文件变化：{path}"))
}
