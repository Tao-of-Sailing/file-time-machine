use crate::book::{self, History};
use crate::capture::{self, ManualScope};
use crate::store::{Error, Result, Store};
use serde_json::{json, Value};
use std::path::Path;
use uuid::Uuid;

pub(crate) fn manual_row(name: &str, note: &str, key: &str, checkpoint: Option<&str>) -> Result<Value> {
    if name.trim().is_empty() || name.chars().count() > 40 { return Err(Error::Message("轮次名称需为1至40字")); }
    if note.chars().count() > 200 { return Err(Error::Message("说明最多200字")); }
    Ok(json!({"id": key, "name": name, "note": note, "checkpoint": checkpoint}))
}

pub(crate) fn append_manual(store: &Store, row: Value) -> Result<()> {
    book::ensure_external(store)?;
    let exports = store.exports.as_ref().ok_or(Error::Message("历史库缺少导出目录"))?;
    let guard = crate::fs_at::dir_at(exports, ".")?;
    crate::publish::lock(&guard)?;
    let mut rows = book::load_rounds(store)?;
    rows.push(row);
    book::validate_rounds(store, &rows)?;
    crate::publish::replace_json(exports, "rounds.json", &json!({"schema": 1, "rounds": rows}))
}

pub fn snapshot(source: &Path, destination: &Path, include: Option<Vec<String>>, name: Option<&str>) -> Result<String> {
    let scope = ManualScope::new(include, false)?;
    if let Some(name) = name {
        let mut row = manual_row(name.trim(), "", &Uuid::new_v4().simple().to_string(), None)?;
        if destination.join("format").exists() {
            let store = Store::open(destination.to_path_buf())?;
            if let Some(id) = book::validated_rounds(&store)?.iter().find_map(|r| r["checkpoint"].as_str()) {
                let point = store.point(id)?;
                if point.source != source.canonicalize()?.to_string_lossy()
                    || point.include != scope.include || point.visible_only {
                    return Err(Error::Message("轮次必须属于同一工程和取样范围"));
                }
            }
        }
        let id = capture::manual(source, destination, None, &scope)?;
        row["checkpoint"] = json!(&id);
        if let Err(error) = append_manual(&Store::open(destination.to_path_buf())?, row) {
            return Err(Error::Changed(format!("检查点 {id} 已保存，轮次关联失败：{}", error.message())));
        }
        Ok(id)
    } else {
        capture::manual(source, destination, None, &scope)
    }
}

pub fn read(destination: &Path, command: &str, args: &[String]) -> Result<Value> {
    let store = Store::open(destination.to_path_buf())?;
    if command == "list" {
        let points = store.points()?.into_iter().map(|point| json!({
            "id": point.id, "captured_at": point.captured_at, "source": point.source, "include": point.include,
            "origin": if point.git.is_some() { "项目提交" } else { "辅助快照" },
            "commit": point.git.as_ref().map(|git| &git.commit),
        })).collect();
        return Ok(Value::Array(points));
    }
    let (old, new) = (store.point(&args[0])?, store.point(&args[1])?);
    let changes = book::verified_changes(&store, Some(&old), &new)?;
    match command {
        "changes" => Ok(json!(changes)),
        "diff" => {
            let path = &args[2];
            if !changes.contains_key(path) { return Err(Error::Message("路径不在变更清单中")); }
            Ok(json!(diff(&store, &old, &new, path)?))
        }
        "export" => {
            let selected: std::collections::BTreeSet<_> = args[2..].iter().collect();
            let mut data = format!("# 选中变更交接\n\n检查点：{} → {}\n\n来源：未知\n\n", old.id, new.id);
            for path in selected {
                let state = changes.get(path).ok_or(Error::Message("所选路径必须在变更清单中"))?;
                let label = json!(path).to_string().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
                data.push_str(&format!("- {state}：{label}\n"));
            }
            book::ensure_external(&store)?;
            let exports = store.exports.as_ref().ok_or(Error::Message("历史库缺少导出目录"))?;
            let name = format!("{}.md", Uuid::new_v4().simple());
            crate::publish::publish(exports, &name, data.as_bytes())?;
            Ok(json!(destination.canonicalize()?.join("exports").join(name)))
        }
        _ => Err(Error::Message("未知命令")),
    }
}

fn diff(store: &Store, old: &crate::store::Point, new: &crate::store::Point, path: &str) -> Result<String> {
    let old = book::content(store, old, path)?;
    let new = book::content(store, new, path)?;
    crate::text::unified(old.as_deref(), new.as_deref(), path)
}

pub(crate) fn review(store: &Store, id: Option<&str>, path: Option<&str>, selected: bool) -> Result<(Value, Option<String>)> {
    let history = History::open(store)?;
    if history.rows.is_empty() { return Err(Error::Message("此工程没有已关联的任务记录")); }
    if !selected { return Ok((json!({"rounds": history.rows}), None)); }
    let row = if let Some(id) = id {
        history.rows.iter().find(|row| row["id"] == id)
    } else { history.rows.last() }.ok_or(Error::Message("找不到指定轮次"))?;
    let (before, after) = history.bounds(row);
    let (mut states, unavailable) = book::history_changes(store, before, after)?;
    states.retain(|_, state| *state != "未变化" || path.is_some());
    let changes = states.iter().filter(|(_, state)| **state != "未变化").collect::<std::collections::BTreeMap<_, _>>();
    let mut data = json!({"rounds": history.rows, "before": before.map(|p| &p.id), "after": after.map(|p| &p.id), "changes": changes});
    if let Some(path) = path {
        let state = states.get(path).ok_or(Error::Message("本轮没有该相对路径"))?;
        if unavailable { return Err(Error::Message("旧版来源不可用")); }
        data["path"] = json!(path);
        data["state"] = json!(state);
        if let (Some(old), Some(new)) = (before, after) {
            if *state != "未变化" {
                match diff(store, old, new, path) {
                    Ok(value) => data["diff"] = json!(value),
                    Err(Error::Changed(reason)) if crate::storage::info_size(&reason).is_some() => data["message"] = json!(reason),
                    Err(Error::Message("暂只支持UTF-8文本差异")) => data["message"] = json!("暂只支持UTF-8文本差异"),
                    Err(error) => return Err(error),
                }
            }
        }
    }
    Ok((data, row["id"].as_str().map(str::to_owned)))
}
