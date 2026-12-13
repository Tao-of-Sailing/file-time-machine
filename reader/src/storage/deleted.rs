use super::{checked_history, info_size, project, project_ids, INVALID};
use crate::book::{self, Column};
use crate::filters::{excluded, sensitive};
use crate::fs_at::{self, Dir};
use crate::store::{basename, Error, Point, Result, Store};
use crate::{moves, preview, publish, recording};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io;
use std::path::Path;

const NOT_SAVED: Error = Error::Message("没有可核验的删除前原文。请重新查看已删除文件。");
const OUTSIDE: Error = Error::Message("请选择工程和历史库之外的本机目录，不可经过链接。");

fn private(path: &str) -> bool {
    if !crate::store::is_relative(path) {
        return true;
    }
    let mut parts = path.split('/').peekable();
    while let Some(p) = parts.next() {
        if excluded(p, parts.peek().is_some()).is_some() {
            return true;
        }
    }
    false
}

fn verified(store: &Store, point: &Point, path: &str) -> Result<Vec<u8>> {
    let entry = point.files.get(path).ok_or(NOT_SAVED)?;
    if point.git.is_some() || private(path) {
        return Err(NOT_SAVED);
    }
    let data = store.object(&entry.sha256)?;
    if data.len() as u64 != entry.size || sensitive(&data).is_some() {
        return Err(NOT_SAVED);
    }
    Ok(data)
}

// Never infer a deletion from a missing source tree, an unreadable object or
// an exclusion. The two manifests, not the current filesystem, are evidence.
fn entries(store: &Store, id: &str, target: Option<(&str, &str)>) -> Result<Vec<Value>> {
    let history = checked_history(store, id)?;
    let mut result = Vec::new();
    let mut inspected = std::collections::BTreeMap::new();
    for (i, row) in history.rows.iter().enumerate().rev() {
        if target.is_some_and(|(r, _)| row["id"] != r) {
            continue;
        }
        let (Some(old), Some(new)) = history.bounds(row) else {
            continue;
        };
        if old.scope() != new.scope() || old.git.is_some() || new.git.is_some() {
            continue;
        }
        let endpoint = history
            .points
            .iter()
            .position(|p| p.id == old.id)
            .ok_or(INVALID)?;
        let states = book::states(Some(old), Some(new), false);
        if !states.values().any(|v| *v == "删除") {
            continue;
        }
        let column = Column {
            row,
            before: Some(old),
            after: Some(new),
            states,
            missing: BTreeSet::new(),
            adjacent: None,
        };
        let pairs = moves::detect(store, &column)?;
        for (path, state) in &column.states {
            if *state != "删除"
                || target.is_some_and(|(_, p)| path != p)
                || private(path)
                || pairs.iter().any(|m| m.old == *path && m.kind != "candidate")
            {
                continue;
            }
            if [old, new].iter().any(|point| {
                point.skipped.iter().any(|p| {
                    (path == p && point.skip_reasons.get(p).and_then(|s| info_size(s)).is_none())
                        || path.strip_prefix(p).is_some_and(|s| s.starts_with('/'))
                })
            }) {
                continue;
            }
            let info = old.skip_reasons.get(path).and_then(|s| info_size(s));
            let size = old.files.get(path).map(|f| f.size).or(info);
            if size.is_none() {
                continue;
            }
            let mut kind = if info.is_some() { "info" } else { "unavailable" };
            let mut version = None;
            // Only walk back over a contiguous series of explicit size limits.
            // An earlier version is never labelled as the deletion endpoint.
            for p in history.points[..=endpoint]
                .iter()
                .rev()
                .filter(|p| p.scope() == old.scope())
            {
                if p.git.is_some() {
                    break;
                }
                if let Some(entry) = p.files.get(path) {
                    if *inspected
                        .entry((&entry.sha256, entry.size))
                        .or_insert_with(|| verified(store, p, path).is_ok())
                    {
                        kind = if p.id == old.id { "exact" } else { "earlier" };
                        version = Some(
                            json!({"id":p.id,"time":p.captured_at,"size":entry.size,"sha":entry.sha256}),
                        );
                        break;
                    }
                } else if p.skip_reasons.get(path).and_then(|s| info_size(s)).is_none() {
                    break;
                }
            }
            result.push(json!({"round":row["id"],"number":i+1,"at":new.captured_at,
                "tool":recording::origin(row),"path":path,"size":size,"kind":kind,"version":version,
                "candidate":pairs.iter().any(|m|m.old==*path)}));
        }
    }
    Ok(result)
}

pub(super) fn list(root: &Dir, id: &str) -> Result<Value> {
    Ok(json!(entries(&project(root, id)?, id, None)?))
}

pub(super) fn read(root: &Dir, req: &Value, destination: Option<&Path>) -> Result<Value> {
    let field = |s: &str| req[s].as_str().ok_or(INVALID);
    let (id, path) = (field("id")?, field("path")?);
    let store = project(root, id)?;
    let item = entries(&store, id, Some((field("round")?, path)))?
        .pop()
        .ok_or(NOT_SAVED)?;
    if !item["version"].is_object() || item["version"] != req["version"] || item["kind"] != req["kind"] {
        return Err(NOT_SAVED);
    }
    let point = store.point(item["version"]["id"].as_str().ok_or(INVALID)?)?;
    let data = verified(&store, &point, path)?;
    let source = Path::new(&point.source);
    if let Some(to) = destination {
        let parent = to.parent().ok_or(OUTSIDE)?;
        if !to.is_absolute() || !fs_at::same_location(parent, &parent.canonicalize()?) {
            return Err(OUTSIDE);
        }
        let dir = fs_at::open_dir(parent)?;
        if fs_at::ancestor(&dir, fs_at::identity(root)?)? {
            return Err(OUTSIDE);
        }
        let ids = project_ids(root)?;
        let resolved = fs_at::source_path(parent)?;
        if resolved.ancestors().any(|p| ids.contains(&recording::key(p))) {
            return Err(OUTSIDE);
        }
        if source.is_dir() && fs_at::ancestor(&dir, fs_at::identity(&fs_at::open_dir(source)?)?)? {
            return Err(OUTSIDE);
        }
        let name = to.file_name().and_then(|n| n.to_str()).ok_or(OUTSIDE)?;
        if name.contains(['/', '\\', ':']) || name.starts_with('.') {
            return Err(OUTSIDE);
        }
        if fs_at::free_bytes(&dir)? < data.len() as u64 {
            return Err(Error::Message("目标磁盘空间不足"));
        }
        match publish::publish(&dir, name, &data) {
            Err(Error::Io(e)) if e.kind() == io::ErrorKind::AlreadyExists => {
                return Err(Error::Message("已有同名文件，请换一个名字。原文件未变。"))
            }
            other => other?,
        }
        return Ok(json!({"name":name,"size":data.len()}));
    }
    if data.len() > 8_000_000 {
        return Err(Error::Message("文件较大，请另存副本后查看完整原文。"));
    }
    let mut view = preview::render(&data, source, &store.path)?;
    view["name"] = json!(basename(path));
    Ok(view)
}
