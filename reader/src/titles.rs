//! Presentation metadata. Never replace a checkpoint, a task or its original name.
use crate::book::{ensure_external, validated_rounds};
use crate::store::{basename, decode, Error, Result, Store};
use crate::{fs_at, publish, recording::SENSITIVE};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

const FILE: &str = "title-overrides.json";
pub(crate) type Names = BTreeMap<String, String>;
const INVALID: Error = Error::Message("请输入 1–40 个字的单行标题，不含敏感信息。");

fn safe(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= 40
        && !name.chars().any(char::is_control)
        && !SENSITIVE.is_match(name)
}
pub(crate) fn load(store: &Store) -> Result<Names> {
    let Some(bytes) = store.export(FILE)? else {
        return Ok(Names::new());
    };
    let names: Names = decode(&bytes)?;
    if names
        .iter()
        .any(|(id, name)| uuid::Uuid::parse_str(id).is_err() || !safe(name))
    {
        return Err(Error::Message("无法核对自定义标题，已保留原文件。"));
    }
    Ok(names)
}

pub(crate) fn rename(store: &Store, req: &Value) -> Result<Value> {
    let id = req["round_id"].as_str().ok_or(INVALID)?;
    let name = req["name"].as_str().ok_or(INVALID)?.trim();
    if !name.is_empty() && !safe(name) {
        return Err(INVALID);
    }
    ensure_external(store)?;
    let dir = store
        .exports
        .as_ref()
        .ok_or(Error::Message("此历史库没有轮次目录"))?;
    fs_at::check_writable_storage(dir)?;
    publish::lock(dir)?;
    let rows = validated_rounds(store)?;
    if !rows.iter().any(|r| r["id"] == id) {
        return Err(Error::Message("此工程没有该轮次"));
    }
    let mut names = load(store)?;
    let previous = names.get(id).map(String::as_str).unwrap_or_default();
    if previous != name {
        if req["previous"] != previous {
            return Err(Error::Message("另一窗口已更改标题，请刷新后重试。"));
        }
        if name.is_empty() {
            names.remove(id);
        } else {
            names.insert(id.into(), name.into());
        }
        publish::replace_json(dir, FILE, &names)?;
    }
    Ok(json!({"round_id":id,"manual_title":name}))
}

fn concise(s: &str, limit: usize) -> String {
    if s.chars().count() <= limit {
        return s.into();
    }
    s.chars().take(limit - 1).chain(['…']).collect()
}

fn supported(result: &str, changes: &serde_json::Map<String, Value>) -> bool {
    if !safe(result)
        || result.chars().count() < 4
        || result.chars().count() > 30
        || [
            "计划",
            "准备",
            "待办",
            "请",
            "接下来",
            "打算",
            "建议",
            "尚未",
            "没有",
            "无法",
            "失败",
            "即将",
            "完成",
            "通过",
            "验证",
            "成功",
            "应该",
            "全部",
            "测试了",
            "以后",
            "下一步",
            "可能",
            "将会",
            "可以",
            "然后",
            "确认",
            "是否",
            "预计",
            "需要",
            "？",
            "?",
            "…",
            "...",
        ]
        .iter()
        .any(|s| result.contains(s))
    {
        return false;
    }
    let kinds: &[&str] = if ["新增", "创建", "新建", "添加"]
        .iter()
        .any(|k| result.starts_with(k))
    {
        &["新增"]
    } else if ["移除", "删除"].iter().any(|k| result.starts_with(k)) {
        &["删除"]
    } else if [
        "调整", "修改", "更新", "补充", "整理", "重写", "编辑", "完善", "重构", "优化", "修订",
    ]
    .iter()
    .any(|k| result.starts_with(k))
    {
        &["修改", "新增"]
    } else {
        return false;
    };
    changes.iter().any(|(path, op)| {
        let stem = Path::new(path).file_stem().and_then(|x| x.to_str()).unwrap_or("");
        kinds.iter().any(|k| op == *k)
            && (result.contains(basename(path))
                || (stem.chars().count() >= if stem.is_ascii() { 4 } else { 2 } && result.contains(stem)))
    })
}

// Use the task, never a display preference, to choose the language of
// generated titles. A file name is not evidence of the user's language.
fn english_task(task: &str, changes: &serde_json::Map<String, Value>) -> bool {
    // Keep the ordinary case independent of the number of files in the round.
    if task.is_ascii() {
        return task.chars().any(|c| c.is_ascii_alphabetic());
    }
    if !task.chars().any(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    let mut words = task.to_owned();
    for path in changes.keys() {
        let name = basename(path);
        if path != name && words.contains(path) {
            words = words.replace(path, " ");
        } else if name.contains('.') && words.contains(name) {
            words = words.replace(name, " ");
        }
        if words.trim().is_empty() {
            return false;
        }
    }
    let text = words.trim_start_matches(|c: char| !c.is_alphabetic());
    let first = text
        .split(|c: char| !c.is_ascii_alphabetic())
        .next()
        .unwrap_or("");
    if matches!(
        first.to_ascii_lowercase().as_str(),
        "add"
            | "update"
            | "fix"
            | "edit"
            | "create"
            | "delete"
            | "remove"
            | "change"
            | "move"
            | "please"
            | "rename"
            | "write"
            | "replace"
    ) {
        return true;
    }
    text.chars().any(|c| c.is_ascii_alphabetic())
        && !text
            .chars()
            .any(|c| matches!(c, '\u{3400}'..='\u{9fff}' | '\u{3040}'..='\u{30ff}'))
}

// The prompt is only safe background, never evidence that work was completed.
pub(crate) fn suggested(row: &Value) -> String {
    let original = row["name"].as_str().unwrap_or_default();
    let status = row["status"].as_str().unwrap_or("manual");
    if status == "initial" {
        return "建立项目初始快照".into();
    }
    if status == "manual" && safe(original) {
        return original.into();
    }
    let Some(changes) = row["changed_paths"].as_object().filter(|m| !m.is_empty()) else {
        return "项目文件变化".into();
    };
    let note = row["note"].as_str().unwrap_or("");
    let english = english_task(original, changes);
    if !english && status == "completed" && !note.contains("归属未知") {
        if let Some((_, result)) = note.rsplit_once('。') {
            let result = result.trim().trim_start_matches('已').replace('`', "");
            if supported(&result, changes) {
                return result;
            }
        }
    }
    let count = changes.len();
    let kind = changes.values().next().and_then(Value::as_str).unwrap_or("");
    let verb = if matches!(kind, "新增" | "修改" | "删除") && changes.values().all(|v| v == kind) {
        kind
    } else {
        "更新"
    };
    let mut names = Vec::new();
    for path in changes.keys() {
        let name = basename(path);
        if !SENSITIVE.is_match(name) && !name.chars().any(char::is_control) && !names.contains(&name) {
            names.push(name);
        }
        if names.len() == 3 {
            break;
        }
    }
    if english {
        let action = match verb {
            "新增" => "Added",
            "删除" => "Deleted",
            _ => "Updated",
        };
        return match (count, names.first()) {
            (1, Some(name)) => format!("{action} {}", concise(name, 32)),
            (1, None) => format!("{action} one file"),
            (_, Some(name)) => format!("{action} {count} files ({}, …)", concise(name, 16)),
            _ => format!("{action} {count} files"),
        };
    }
    if names.is_empty() {
        return format!("{verb} {count} 个文件");
    }
    if count == 1 {
        return format!("{verb} {}", concise(names[0], 34));
    }
    if verb == "新增" && count >= 4 {
        let mut entry = false;
        let mut spec = false;
        let mut modules = 0;
        for path in changes.keys() {
            let p = Path::new(path);
            let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            entry |= matches!(stem.as_str(), "main" | "index" | "app");
            spec |= ["spec", "规范", "规格"].iter().any(|s| stem.contains(s));
            modules += usize::from(matches!(
                p.extension().and_then(|v| v.to_str()),
                Some("ts" | "js" | "jsx" | "tsx" | "rs" | "swift" | "py" | "go" | "cs" | "gd")
            ));
        }
        if entry && spec && modules >= 3 {
            return format!("新增工程入口、模块与规格文档等 {count} 个文件");
        }
    }
    let label = names.iter().map(|x| concise(x, 8)).collect::<Vec<_>>().join("、");
    let rest = if count > names.len() { "等" } else { "，共" };
    format!("{verb} {label}{rest} {count} 个文件")
}

pub(crate) fn decorate(names: &Names, row: &Value, out: &mut Value) {
    let name = suggested(row);
    let chosen = names.get(row["id"].as_str().unwrap_or_default());
    out["suggested_title"] = json!(name);
    out["manual_title"] = json!(chosen.map(String::as_str).unwrap_or_default());
    out["display_title"] = json!(chosen.unwrap_or(&name));
    if row["status"].is_string() && row["status"] != "initial" && row["status"] != "manual" {
        if let Some(s) = row["name"].as_str().filter(|s| safe(s)) {
            out["background"] = json!(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles_follow_tasks_and_never_the_display_language() {
        let mut row = json!({"id":"round","status":"completed","note":"修改 1。已更新中文.txt",
            "name":"Update 中文.txt","changed_paths":{"中文.txt":"修改"}});
        assert_eq!(suggested(&row), "Updated 中文.txt");
        row["name"] = json!("Could you revise 文档/中文.txt?");
        row["changed_paths"] = json!({"文档/中文.txt":"修改"});
        assert_eq!(suggested(&row), "Updated 中文.txt");
        row["name"] = json!("请更新中文.txt");
        assert_eq!(suggested(&row), "更新中文.txt");
        row["changed_paths"] = json!({"notes.md":"修改"});
        row["name"] = json!("请修改 notes.md");
        assert_eq!(suggested(&row), "修改 notes.md");
        row["name"] = json!("Update notes.md");
        let mut out = json!({});
        let names = Names::from([("round".into(), "删除 / Rename".into())]);
        decorate(&names, &row, &mut out);
        assert_eq!(out["display_title"], "删除 / Rename");
        assert_eq!(out["suggested_title"], "Updated notes.md");
        assert_eq!(out["background"], "Update notes.md");
    }

    #[test]
    fn derive_legacy_titles() {
        let files = [
            "规格.md",
            "index.html",
            "src/猫模型.ts",
            "src/状态.ts",
            "src/音效.ts",
            "src/界面.ts",
            "src/控制器.ts",
            "src/记录.ts",
            "样式.css",
            "通知.ts",
            "src/设置.ts",
        ];
        let mut changes = serde_json::Map::new();
        for name in files {
            changes.insert(name.into(), json!("新增"));
        }
        let mut row = json!({"name":"确认","note":"新增 11。","status":"completed","changed_paths":changes});
        assert_eq!(suggested(&row), "新增工程入口、模块与规格文档等 11 个文件");
        changes.clear();
        for name in &files[2..] {
            changes.insert((*name).into(), json!("修改"));
        }
        changes.insert("src/界面.ts".into(), json!("新增"));
        row["changed_paths"] = Value::Object(changes);
        row["name"] = json!("请先阅读文档");
        row["note"] = json!("新增 1、修改 8。已经全部完成");
        let fallback = suggested(&row);
        assert!(fallback.contains("9 个文件") && !fallback.contains("请先") && !fallback.contains("完成"));
        row["note"] = json!("新增 1、修改 8。已更新猫模型、互动逻辑与界面");
        assert_eq!(suggested(&row), "更新猫模型、互动逻辑与界面");
    }

    #[test]
    fn result_and_changes_only() {
        let mut row = json!({"status":"completed","name":"请先阅读并完成实现","note":"修改 1。已调整航道图的对比度","changed_paths":{"图件/航道图.png":"修改"}});
        assert_eq!(suggested(&row), "调整航道图的对比度");
        for note in [
            "修改 1。计划更新航道图",
            "修改 1。已删除航道图",
            "修改 1。更新航道图，已全部完成",
            "修改 1。新增图例",
            "修改 1。修改航道图 token=fixture",
            "修改 1。更新其他文稿",
            "修改 1。继续",
        ] {
            row["note"] = json!(note);
            assert_eq!(suggested(&row), "修改 航道图.png");
        }
        row["status"] = json!("initial");
        assert_eq!(suggested(&row), "建立项目初始快照");
    }
}
