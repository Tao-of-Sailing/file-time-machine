//! Only the native application can manage its own external records directory.
mod deleted;
mod policy;
mod sessions;
pub mod uninstall;
pub mod installation;
pub mod language;
pub(crate) use sessions::Sessions;
use crate::fs_at::{self, Dir, Kind};
use crate::store::{hex, Error, Result, Store};
pub(crate) use policy::{info_size, Budget};
use serde_json::{json, Value};
use std::io;
use std::path::Path;

const INVALID: Error = Error::Message("本机历史目录无效或存在链接");

fn open_root(create: bool) -> Result<Option<Dir>> {
    let path = fs_at::records_root()?;
    let parent = path.parent().ok_or(INVALID)?;
    if !fs_at::same_location(parent, &parent.canonicalize()?) {
        return Err(INVALID);
    }
    let dir = fs_at::open_dir(parent)?;
    let name = path.file_name().and_then(|p| p.to_str()).ok_or(INVALID)?;
    if create {
        fs_at::mkdir_at(&dir, name)?;
    }
    match fs_at::dir_at(&dir, name) {
        Ok(root) => {
            fs_at::check_writable_storage(&root)?;
            Ok(Some(root))
        }
        Err(Error::Io(e)) if !create && e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn project_ids(root: &Dir) -> Result<Vec<String>> {
    Ok(fs_at::names(root)?.into_iter().filter(|id| hex(id, 64)).collect())
}

fn project(root: &Dir, id: &str) -> Result<Store> {
    if !hex(id, 64) {
        return Err(INVALID);
    }
    let dir = fs_at::dir_at(root, id)?;
    fs_at::check_writable_storage(&dir)?;
    Store::from_root(fs_at::records_root()?.join(id), &dir)
}

fn stored_bytes(store: &Store) -> Result<u64> {
    let mut total = 0u64;
    for name in fs_at::names(&store.objects)? {
        let meta = fs_at::stat_at(&store.objects, &name)?;
        if meta.kind != Kind::File {
            return Err(INVALID);
        }
        total = total.saturating_add(meta.size);
    }
    Ok(total)
}

use crate::book::History;
use crate::recording::key;
use crate::store::sha256;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn alert(
    root: &Dir,
    id: &str,
    history: &History,
    skipped: Option<&BTreeMap<String, String>>,
) -> Result<Option<String>> {
    let count = skipped
        .into_iter()
        .flat_map(|v| v.values())
        .filter(|s| info_size(s).is_some())
        .count();
    if count > 0 {
        return Ok(Some(format!(
            "{count} 个文件仅记录信息 · 未保存原文。请在独立应用的「存储管理」核对限额。"
        )));
    }
    let Ok(settings) = policy::Settings::load(root) else {
        return Ok(Some("存储策略无法读取，请在独立应用中核对。".into()));
    };
    let notify = settings.for_project(id).notify * 1_000_000;
    if notify > 0 {
        let mut sum = 0u64;
        let mut seen = BTreeSet::new();
        for entry in history
            .points
            .iter()
            .filter(|p| p.git.is_none())
            .flat_map(|p| p.files.values())
        {
            if seen.insert(&entry.sha256) {
                sum = sum.saturating_add(entry.size);
            }
            if sum >= notify {
                if stored_bytes(&project(root, id)?)? >= notify {
                    return Ok(Some(
                        "工程原文占用已达到提醒值。可在独立应用的「存储管理」查看。".into(),
                    ));
                }
                break;
            }
        }
    }
    Ok(None)
}

fn checked_history(store: &Store, id: &str) -> Result<History> {
    let history = History::open(store)?;
    if history
        .points
        .iter()
        .any(|p| key(Path::new(&p.source)) != id || p.files.values().any(|entry| !hex(&entry.sha256, 64)))
    {
        return Err(Error::Message("工程与本机历史不匹配"));
    }
    Ok(history)
}

#[cfg(target_os = "macos")]
fn exclusive(dir: &Dir, name: &str, allocated: u64) -> Option<u64> {
    crate::fs_at::private_bytes(dir, name).map(|n| n.min(allocated))
}

#[cfg(not(target_os = "macos"))]
fn exclusive(_dir: &Dir, _name: &str, allocated: u64) -> Option<u64> {
    Some(allocated)
}

#[derive(Default)]
struct Usage {
    allocated: u64,
    private: u64,
    compression: u64,
    unknown: bool,
}

fn usage(dir: &Dir) -> Result<Usage> {
    let mut total = Usage::default();
    for name in fs_at::names(dir)? {
        let meta = fs_at::stat_at(dir, &name)?;
        if meta.kind != Kind::File {
            continue;
        }
        let allocated = fs_at::allocated(dir, &name)?;
        total.allocated = total.allocated.saturating_add(allocated);
        total.compression = total
            .compression
            .saturating_add(meta.size.saturating_sub(allocated));
        if let Some(private) = exclusive(dir, &name, allocated) {
            total.private = total.private.saturating_add(private);
        } else {
            total.unknown = true;
        }
    }
    Ok(total)
}

fn bytes(dir: &Dir) -> Result<u64> {
    let mut sum = 0u64;
    for name in fs_at::names(dir)? {
        let meta = fs_at::stat_at(dir, &name)?;
        if meta.kind == Kind::File {
            sum = sum.saturating_add(fs_at::allocated(dir, &name)?);
        }
    }
    Ok(sum)
}

fn summary(root: &Dir, id: &str) -> Result<Value> {
    let store = project(root, id)?;
    let history = checked_history(&store, id)?;
    let last = history.points.last().ok_or(Error::Message("尚无工程检查点"))?;
    let mut unique = BTreeMap::new();
    let (mut logical, mut referenced, mut git, mut limited) = (0u64, 0u64, 0u64, 0);
    let mut large = BTreeMap::new();
    let mut growth = Vec::new();
    for p in &history.points {
        let mut delta = 0u64;
        limited += p.skip_reasons.values().filter(|s| info_size(s).is_some()).count();
        for (path, item) in &p.files {
            if p.git.is_some() {
                git = git.saturating_add(item.size);
                continue;
            }
            logical = logical.saturating_add(item.size);
            let entry = unique.entry(&item.sha256).or_insert((0u64, item.size));
            if entry.0 == 0 {
                referenced = referenced.saturating_add(item.size);
                delta = delta.saturating_add(item.size);
            }
            entry.0 += 1;
            if p.auto {
                let size = large.entry(path).or_insert(0);
                *size = (*size).max(item.size);
            }
        }
        if delta > 0 {
            growth.push(json!({"time":p.captured_at,"size":delta}));
        }
    }
    let mut large: Vec<_> = large.into_iter().collect();
    large.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
    large.truncate(5);
    let shared = unique
        .values()
        .filter(|(count, _)| *count > 1)
        .map(|(_, size)| *size)
        .fold(0u64, u64::saturating_add);
    let payload = stored_bytes(&store)?;
    let objects = usage(&store.objects)?;
    let metadata = bytes(&store.checkpoints)?
        + store.exports.as_ref().map(bytes).transpose()?.unwrap_or(0)
        + bytes(&fs_at::dir_at(root, id)?)?;
    let name = Path::new(&last.source)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("本机工程");
    let source = last.source.strip_prefix(r"\\?\").unwrap_or(&last.source);
    Ok(
        json!({"id":id,"name":name,"source":source,"logical":logical,"git":git,
        "referenced":referenced,"shared":shared,"payload":payload,"allocated":objects.allocated,"metadata":metadata,
        "exclusive":(!objects.unknown).then_some(objects.private),"compression":objects.compression,
        "limited":limited,"large":large,"growth":growth.into_iter().rev().take(6).collect::<Vec<_>>(),
        "rounds":history.rows.len(),"points":history.points.len()}),
    )
}

fn overview() -> Result<Value> {
    let mut projects = Vec::new();
    let mut settings = policy::Settings::default();
    let mut free = None;
    if let Some(root) = open_root(false)? {
        fs_at::lock(&root, false, None)?;
        settings = policy::Settings::load(&root)?;
        free = Some(fs_at::free_bytes(&root)?);
        for id in project_ids(&root)? {
            projects.push(summary(&root, &id).unwrap_or_else(|e| json!({"id":id,"error":e.message()})));
        }
    }
    Ok(json!({"projects":projects,"settings":settings,"free":free,
        "cache": crate::preview::cache_bytes(false),"cacheLimit":crate::preview::CAPACITY}))
}

fn locked(write: bool) -> Result<Dir> {
    let root = open_root(false)?.ok_or(INVALID)?;
    fs_at::lock(&root, write, None)?;
    Ok(root)
}

pub fn save_copy(request: &Value, destination: &Path) -> Result<Value> {
    deleted::read(&locked(false)?, request, Some(destination))
}

pub fn handle(request: &Value) -> Result<Value> {
    match request["op"].as_str() {
        Some("storage") => overview(),
        Some("storage_analyze") => cleanup(&locked(false)?, request, false),
        Some("storage_clean") => cleanup(&locked(true)?, request, true),
        Some("storage_cache") => Ok(json!(crate::preview::cache_bytes(request["confirm"] == true))),
        Some("storage_policy") => policy::save(request),
        Some("storage_deleted") => deleted::list(&locked(false)?, request["id"].as_str().ok_or(INVALID)?),
        Some("storage_preview") => deleted::read(&locked(false)?, request, None),
        _ => Err(INVALID),
    }
}

// All published checkpoints, including unlisted checkpoints between two tasks,
// are roots. Unknown names, links, unfinished writes and damaged payloads are
// never disposable. Recompute under both writer locks before applying a plan.
fn cleanup(root: &Dir, req: &Value, apply: bool) -> Result<Value> {
    let id = req["id"].as_str().ok_or(INVALID)?;
    let store = project(root, id)?;
    fs_at::check_writable_storage(&store.objects)?;
    fs_at::lock(&store.objects, true, None)?;
    if apply {
        crate::book::ensure_external(&store)?;
    }
    let history = checked_history(&store, id)?;
    if history.points.is_empty() {
        return Err(INVALID);
    }
    if let Some(state) = store.export("recording.json")? {
        let state: Value = crate::store::decode(&state)?;
        if !state["active"].as_object().is_some_and(|s| s.is_empty()) {
            return Err(Error::Message("工程还有任务在执行，请等任务结束再分析。"));
        }
    }
    let mut keep = BTreeSet::new();
    for point in &history.points {
        for item in point.files.values() {
            keep.insert(item.sha256.clone());
        }
    }
    let (mut freed, mut protected, mut unknown) = (0u64, 0u64, 0u64);
    let mut unused = Vec::new();
    for name in fs_at::names(&store.objects)? {
        let info = fs_at::stat_at(&store.objects, &name)?;
        if info.kind != Kind::File || info.links != 1 || !hex(&name, 64) {
            unknown += 1;
            continue;
        }
        let size = fs_at::allocated(&store.objects, &name)?;
        if keep.contains(&name) {
            protected += size;
            continue;
        }
        if info.size > 500_000_000 || store.object(&name).is_err() {
            unknown += 1;
            continue;
        }
        freed = freed.saturating_add(exclusive(&store.objects, &name, size).unwrap_or(0));
        unused.push((name, info.identity, info.size, info.modified, info.changed));
    }
    let token =
        sha256(&serde_json::to_vec(&(id, &unused, &keep, history.rows.len(), freed)).map_err(|_| INVALID)?);
    if apply {
        if req["confirm"] != true || req["token"] != token || unused.is_empty() {
            return Err(Error::Message("分析结果已变化或尚未确认，请重新分析。"));
        }
        for (name, identity, size, modified, changed) in &unused {
            let info = fs_at::stat_at(&store.objects, name)?;
            if info.kind != Kind::File
                || info.links != 1
                || info.identity != *identity
                || info.size != *size
                || info.modified != *modified
                || info.changed != *changed
            {
                return Err(Error::Message("对象已变化，请重新分析。"));
            }
            fs_at::unlink_at(&store.objects, name)?;
        }
    }
    Ok(
        json!({"token":token,"freed":freed,"protected":protected,"count":unused.len(),
        "points":history.points.len(),"rounds":history.rows.len(),"unknown":unknown}),
    )
}
