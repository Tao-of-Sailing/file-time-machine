use crate::book::{content, Column};
use crate::casefold::fold;
use crate::store::{basename, parents, sha256, Error, Point, Result, Store};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Serialize)]
pub struct Pair {
    pub old: String,
    pub new: String,
    pub kind: &'static str,
}

fn counts(point: &Point) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for entry in point.files.values() {
        *counts.entry(entry.sha256.as_str()).or_default() += 1;
    }
    counts
}

pub fn detect(store: &Store, column: &Column) -> Result<Vec<Pair>> {
    let (Some(before), Some(after)) = (column.before, column.after) else { return Ok(Vec::new()) };
    if !column.missing.is_empty() || before.scope() != after.scope() {
        return Ok(Vec::new());
    }
    let old_count = counts(before);
    let new_count = counts(after);
    let skipped: BTreeSet<_> = before.skipped.iter().chain(&after.skipped).map(String::as_str).collect();
    let mut deleted = Vec::new();
    let mut created = BTreeMap::new();
    for (path, state) in &column.states {
        if skipped.contains(path.as_str()) || parents(path).any(|p| skipped.contains(p)) {
            continue;
        }
        if *state == "删除" {
            let Some(digest) = before.files.get(path).map(|entry|entry.sha256.as_str()) else {continue};
            if old_count[digest] == 1 { deleted.push((path, digest)); }
        } else if *state == "新增" {
            let Some(digest) = after.files.get(path).map(|entry|entry.sha256.as_str()) else {continue};
            if new_count[digest] == 1 { created.insert(digest, path); }
        }
    }
    let mut pairs: Vec<_> = deleted.iter().filter_map(|(path, digest)| created.get(digest).map(|new| {
        Pair { old: (*path).clone(), new: (*new).clone(), kind: "exact" }
    })).collect();
    let mut old_names = BTreeMap::new();
    let mut new_names: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (path, digest) in &deleted {
        if !new_count.contains_key(digest) {
            *old_names.entry(fold(basename(path))).or_insert(0) += 1;
        }
    }
    for (digest, path) in created {
        if !old_count.contains_key(digest) {
            new_names.entry(fold(basename(path))).or_default().push(path);
        }
    }
    for (path, digest) in deleted {
        if new_count.contains_key(digest) { continue; }
        let name = fold(basename(path));
        if old_names[&name] != 1 { continue; }
        let Some(new) = new_names.get(&name).filter(|list| list.len() == 1).map(|list| list[0]) else { continue; };
        if is_similar(store, before, after, path, new)? {
            pairs.push(Pair { old: path.clone(), new: new.clone(),
                kind: if confirmed(store, before, after, path, new)? { "confirmed" } else { "candidate" } });
        }
    }
    Ok(pairs)
}

type Bigrams = HashMap<(char, char), usize>;
fn bigrams(store: &Store, point: &Point, path: &str) -> Result<Option<Bigrams>> {
    if point.files[path].size > 256 * 1024 { return Ok(None); }
    let Some(data) = content(store, point, path)? else { return Ok(None) };
    let Ok(text) = std::str::from_utf8(&data) else { return Ok(None) };
    if text.contains('\0') { return Ok(None); }
    let text = text.split(|c: char| c.is_whitespace() || matches!(c, '\x1c'..='\x1f'))
        .filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    if text.chars().count() < 5 { return Ok(None); }
    let mut result = HashMap::new();
    for pair in text.chars().zip(text.chars().skip(1)) {
        *result.entry(pair).or_default() += 1;
    }
    Ok(Some(result))
}

fn is_similar(store: &Store, before: &Point, after: &Point, old: &str, new: &str) -> Result<bool> {
    match (bigrams(store, before, old), bigrams(store, after, new)) {
        (Ok(Some(a)), Ok(Some(b))) => {
            let common: usize = a.iter().map(|(p, n)| *n.min(b.get(p).unwrap_or(&0))).sum();
            let total = a.values().sum::<usize>() + b.values().sum::<usize>();
            Ok(10 * common >= 3 * total)
        }
        (Err(Error::Unavailable(_)), _) | (_, Err(Error::Unavailable(_))) => Ok(false),
        (Err(error), _) | (_, Err(error)) => Err(error),
        _ => Ok(false),
    }
}

fn confirmed(store: &Store, before: &Point, after: &Point, old: &str, new: &str) -> Result<bool> {
    let (key, expected) = decision(before, after, old, new);
    let Some(data) = store.export(&key)? else { return Ok(false) };
    if data != expected {
        return Err(Error::Message("移动确认记录校验失败"));
    }
    Ok(true)
}

pub fn decision(before: &Point, after: &Point, old: &str, new: &str) -> (String, Vec<u8>) {
    let mut sides = [[before.id.as_str(), old, &before.files[old].sha256],
                     [after.id.as_str(), new, &after.files[new].sha256]];
    sides.sort();
    let strings = |values: &[&str]| values.iter().map(|s| serde_json::to_string(s).unwrap()).collect::<Vec<_>>().join(", ");
    let (source, include, _, _) = after.scope();
    let mode = match (after.auto, after.visible_only) {
        (true, _) => r#""auto""#,
        (false, true) => "true",
        (false, false) => "false",
    };
    let scope = format!("[{}, [{}], {mode}]", serde_json::to_string(source).unwrap(),
        strings(&include.iter().map(String::as_str).collect::<Vec<_>>()));
    // Match the UTF-8 bytes written by the existing Python format, including its separators.
    let expected = format!(r#"{{"schema": 1, "scope": {scope}, "sides": [[{}], [{}]]}}"#,
        strings(&sides[0]), strings(&sides[1]));
    let key = format!("move-{}.json", sha256(expected.as_bytes()));
    (key, expected.into_bytes())
}
