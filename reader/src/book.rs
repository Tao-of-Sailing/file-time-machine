use crate::filters::conditional;
use crate::store::{decode, hex, is_relative, parents, verified, Error, Point, Result, Store};
use crate::{git, moves, preview, text};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const UNKNOWN: Error = Error::Message("无法读取此记录");
const NO_POINT: Error = Error::Message("历史检查点不可用");
const ROUND_FORMAT: Error = Error::Message("轮次记录格式无效");

pub type States = BTreeMap<String, &'static str>;
pub struct Column<'a> {
    pub row: &'a Value,
    pub before: Option<&'a Point>,
    pub after: Option<&'a Point>,
    pub states: States,
    pub missing: BTreeSet<&'a str>,
    pub(crate) adjacent: Option<&'a Point>,
}

pub struct Book {
    path: PathBuf,
    selected: Option<String>,
    file: Option<String>,
    known: BTreeSet<String>,
    writable: bool,
    candidates: BTreeMap<(usize, String, String), (String, String, String, Vec<u8>)>,
}
impl Book {
    pub fn new(path: PathBuf, selected: Option<String>, file: Option<String>) -> Self {
        Self { path, selected, file, known: BTreeSet::new(), writable: false, candidates: BTreeMap::new() }
    }

    pub fn native(path: PathBuf, selected: Option<String>, file: Option<String>) -> Self {
        Self { writable: true, ..Self::new(path, selected, file) }
    }

    pub fn handle(&mut self, request: &Value) -> Result<Value> {
        match request["op"].as_str().ok_or(UNKNOWN)? {
            "catalog" => self.catalog(),
            "choose" => {
                let path = PathBuf::from(request["directory"].as_str().ok_or(UNKNOWN)?);
                let mut next = Self::new(path, None, None);
                next.writable = self.writable;
                let result = next.catalog()?;
                *self = next;
                Ok(result)
            }
            "titles" if self.writable => Ok(json!(crate::titles::load(&Store::open(self.path.clone())?)?)),
            "rename" if self.writable => crate::titles::rename(&Store::open(self.path.clone())?, request),
            "confirm" if self.writable => self.confirm(request),
            "confirm" => Err(Error::Message("只读读取器不能写入移动确认记录")),
            op => {
                let b = request["b"].as_str().ok_or(NO_POINT)?;
                let a = optional_str(&request["a"]).map_err(|_| NO_POINT)?;
                if !self.known.contains(b) || a.is_some_and(|id| !self.known.contains(id)) {
                    return Err(NO_POINT);
                }
                let store = Store::open(self.path.clone())?;
                let before = a.map(|id| store.point(id)).transpose()?;
                let after = store.point(b)?;
                if before.as_ref().is_some_and(|old| old.scope() != after.scope()) {
                    return Err(Error::Message("请选择同一工程和范围的检查点"));
                }
                self.read(op, request, &store, before.as_ref(), &after)
            }
        }
    }

    fn read(&self, op: &str, req: &Value, store: &Store, before: Option<&Point>, after: &Point) -> Result<Value> {
        match op {
            "changes" => {
                Ok(json!(verified_changes(store, before, after)?))
            }
            "comparison" => comparison(req, store, before, after),
            "preview" => {
                let path = req["path"].as_str().ok_or(UNKNOWN)?;
                let bytes = content(store, after, path)?.ok_or(Error::Message("该检查点未记录此文件"))?;
                preview::render(&bytes, Path::new(&after.source), &store.path)
            }
            "diff" => {
                let left = req["left"].as_str().ok_or(UNKNOWN)?;
                let right = req["right"].as_str().ok_or(UNKNOWN)?;
                if left == right && before.is_some_and(|old| !comparable(old, after, left)) {
                    return Err(Error::Message("此文件不在可比较范围内"));
                }
                let old = before.map(|p| content(store, p, left)).transpose()?.flatten();
                let new = content(store, after, right)?;
                if old.is_none() && new.is_none() {
                    return Err(Error::Message("该版本未记录文件"));
                }
                text::compare(old.as_deref(), new.as_deref())
            }
            _ => Err(Error::Message("未知操作")),
        }
    }

    fn catalog(&mut self) -> Result<Value> {
        let store = Store::open(self.path.clone())?;
        let points = store.points()?;
        let rows = load_rounds(&store)?;
        let by_id: BTreeMap<_, _> = points.iter().map(|point| (point.id.as_str(), point)).collect();
        validate(&rows, &by_id)?;
        let mut latest = BTreeMap::new();
        let previous: BTreeMap<_, _> = points.iter().map(|point| {
            (point.id.as_str(), latest.insert(point.scope(), point))
        }).collect();
        let mut file_paths = BTreeSet::new();
        let mut verify = Verification::default();
        let mut availability = BTreeMap::new();
        let mut columns = Vec::new();
        for row in &rows {
            let after = row["checkpoint"].as_str().map(|id| by_id[id]);
            let predecessor = |point: &Point| previous[point.id.as_str()];
            let before = if row.get("before").is_some() {
                row["before"].as_str().map(|id| by_id[id])
            } else {
                after.and_then(predecessor)
            };
            let mut missing = BTreeSet::new();
            for point in before.into_iter().chain(after) {
                let available = match availability.get(point.id.as_str()) {
                    Some(available) => *available,
                    None => {
                        let available = match verify.point(&store, point) {
                            Ok(()) => true,
                            Err(Error::Unavailable(_)) => false,
                            Err(error) => return Err(error),
                        };
                        availability.insert(point.id.as_str(), available);
                        available
                    }
                };
                if !available {
                    missing.insert(point.id.as_str());
                }
            }
            let adjacent = before.filter(|start| {
                row["before"].is_string() && start.auto && after.and_then(predecessor).is_some_and(|p| p.id == start.id)
            }).and_then(predecessor);
            let states = states(before, after, true);
            file_paths.extend(states.keys().cloned());
            columns.push(Column { row, before, after, states, missing, adjacent });
        }
        let pairs = columns.iter().map(|column| moves::detect(&store, column)).collect::<Result<Vec<_>>>()?;
        let mut candidates = BTreeMap::new();
        if self.writable {
            for (index, (column, items)) in columns.iter().zip(&pairs).enumerate() {
                for pair in items.iter().filter(|pair| pair.kind == "candidate") {
                    let (before, after) = (column.before.unwrap(), column.after.unwrap());
                    let (key, data) = moves::decision(before, after, &pair.old, &pair.new);
                    candidates.insert((index, pair.old.clone(), pair.new.clone()),
                        (before.id.clone(), after.id.clone(), key, data));
                }
            }
        }
        let selected = rows.iter().position(|r| r["id"].as_str() == self.selected.as_deref());
        if self.selected.is_some() && selected.is_none() {
            return Err(Error::Message("指定轮次不存在"));
        }
        if let Some(path) = &self.file {
            if !selected.is_some_and(|i| columns[i].states.contains_key(path)) {
                return Err(Error::Message("本轮未记录指定文件"));
            }
        }
        let graph = lineage(&columns, &pairs);
        let project = points.first().map(|p| Path::new(&p.source).file_name().and_then(|p| p.to_str()).unwrap_or(""))
            .unwrap_or("空记录");
        let first = points.last().and_then(|last| points.iter().find(|point| point.scope() == last.scope()));
        let views: Vec<_> = points.iter().map(|p| json!({
            "id": p.id, "time": p.captured_at, "source": if p.git.is_some() { "项目提交" } else { "辅助快照" },
        })).collect();
        let names = self.writable.then(||crate::titles::load(&store).unwrap_or_default());
        let columns: Vec<_> = columns.iter().zip(&pairs).map(|(c, pairs)| {
            let mut counts = BTreeMap::from([("新增", 0), ("修改", 0), ("删除", 0), ("初始记录", 0)]);
            for state in c.states.values() {
                if let Some(count) = counts.get_mut(state) { *count += 1; }
            }
            let mut column = json!({"name": c.row["name"], "note": c.row["note"], "states": c.states,
                "before": c.before.map(|p| &p.id), "after": c.after.map(|p| &p.id),
                "counts": counts, "missing": c.missing, "pairs": pairs});
            if let Some(names) = &names {
                column["round_id"] = c.row["id"].clone();
                crate::titles::decorate(names,c.row,&mut column);
                column["name"] = column.as_object_mut().unwrap().remove("display_title").unwrap();
            }
            if let Some(tool) = crate::recording::origin(c.row) {
                column["tool"] = json!(tool);
            }
            if let Some(status) = c.row.get("status") {
                column["status"] = status.clone();
            }
            column
        }).collect();
        self.known = points.iter().map(|p| p.id.clone()).collect();
        self.candidates = candidates;
        Ok(json!({"project": project, "first": first.map(|p| &p.id), "points": views, "columns": columns,
            "paths": file_paths, "identities": graph.identities, "current": graph.present, "tracks": graph.tracks,
            "index": selected, "path": self.file}))
    }

    fn confirm(&mut self, request: &Value) -> Result<Value> {
        const INVALID: Error = Error::Message("这两条路径不是待核对项");
        let index = request["index"].as_u64().and_then(|number| usize::try_from(number).ok()).ok_or(INVALID)?;
        let old = request["old"].as_str().ok_or(INVALID)?.to_owned();
        let new = request["new"].as_str().ok_or(INVALID)?.to_owned();
        let paths = (index, old, new);
        let expected = self.candidates.get(&paths).ok_or(INVALID)?.clone();
        self.catalog()?;
        let store = Store::open(self.path.clone())?;
        if store.export(&expected.2)?.as_ref() == Some(&expected.3) {
            return self.catalog();
        }
        if self.candidates.get(&paths) != Some(&expected) {
            return Err(Error::Message("文件内容已变化，请重新核对"));
        }
        ensure_external(&store)?;
        let exports = store.exports.as_ref().ok_or(Error::Message("历史库缺少导出目录"))?;
        match crate::publish::publish(exports, &expected.2, &expected.3) {
            Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::AlreadyExists
                && store.export(&expected.2)?.as_ref() == Some(&expected.3) => {}
            result => result?,
        }
        self.catalog()
    }
}

pub(crate) fn ensure_external(store: &Store) -> Result<()> {
    let path = store.path.canonicalize()?;
    for point in store.points()? {
        let source = Path::new(&point.source);
        if !source.is_absolute() { return Err(Error::Message("工程目录无效")); }
        let source = source.canonicalize().unwrap_or_else(|_| source.to_path_buf());
        if path.starts_with(&source) || source.starts_with(&path) {
            return Err(Error::Message("记录必须保存在源工程之外"));
        }
        // Compare actual parent directories on case-insensitive file systems.
        if source.is_dir() && crate::publish::overlap(&source, &path)? {
            return Err(Error::Message("记录必须保存在源工程之外"));
        }
    }
    Ok(())
}

pub(crate) struct History {
    pub rows: Vec<Value>,
    pub(crate) points: Vec<Point>,
    previous: BTreeMap<String, usize>,
}

impl History {
    pub fn open(store: &Store) -> Result<Self> {
        let rows = load_rounds(store)?;
        let points = store.points()?;
        let by_id = points.iter().map(|p| (p.id.as_str(), p)).collect();
        validate(&rows, &by_id)?;
        let mut latest = BTreeMap::new();
        let previous = points.iter().enumerate().filter_map(|(index, point)|
            latest.insert(point.scope(), index).map(|before| (point.id.clone(), before))).collect();
        Ok(Self { rows, points, previous })
    }

    pub fn bounds(&self, row: &Value) -> (Option<&Point>, Option<&Point>) {
        let point = |id: Option<&str>| self.points.iter().find(|point| Some(point.id.as_str()) == id);
        let after = point(row["checkpoint"].as_str());
        let before = if row.get("before").is_some() { point(row["before"].as_str()) } else {
            after.and_then(|after| self.previous.get(&after.id)).map(|index| &self.points[*index])
        };
        (before, after)
    }
}

pub(crate) fn history_changes(store: &Store, before: Option<&Point>, after: Option<&Point>) -> Result<(States, bool)> {
    let Some(after) = after else { return Ok((BTreeMap::new(), false)) };
    let mut unavailable = false;
    let mut verify = Verification::default();
    for point in before.into_iter().chain(Some(after)) {
        match verify.point(store, point) {
            Ok(()) => {}
            Err(Error::Unavailable(_)) => unavailable = true,
            Err(error) => return Err(error),
        }
    }
    Ok((states(before, Some(after), true), unavailable))
}

pub fn content(store: &Store, point: &Point, path: &str) -> Result<Option<Vec<u8>>> {
    if let Some(reason) = point.skip_reasons.get(path).filter(|s| crate::storage::info_size(s).is_some()) {
        return Err(Error::Changed(reason.clone()));
    }
    let Some(entry) = point.files.get(path) else { return Ok(None) };
    let data = if point.git.is_some() {
        verified(git::content(point, path)?, &entry.sha256)?
    } else {
        store.object(&entry.sha256)?
    };
    Ok(Some(data))
}

pub(crate) fn verified_changes(store: &Store, before: Option<&Point>, after: &Point) -> Result<States> {
    if before.is_some_and(|point| point.scope() != after.scope()) {
        return Err(Error::Message("只能比较同一目录且取样范围一致的检查点"));
    }
    Verification::default().pair(store, before, after)?;
    Ok(states(before, Some(after), false))
}

pub(crate) fn validated_rounds(store: &Store) -> Result<Vec<Value>> {
    let rows = load_rounds(store)?;
    validate_rounds(store, &rows)?;
    Ok(rows)
}

pub(crate) fn validate_rounds(store: &Store, rows: &[Value]) -> Result<()> {
    if rows.is_empty() { return Ok(()); }
    let points = store.points()?;
    validate(rows, &points.iter().map(|p| (p.id.as_str(), p)).collect())
}

// Digests and selected bytes are shared only within one request.
#[derive(Default)]
struct Verification<'a> {
    checked: BTreeSet<&'a str>,
    retain: BTreeMap<&'a str, Vec<u8>>,
}

impl<'a> Verification<'a> {
    fn pair(&mut self, store: &Store, before: Option<&'a Point>, after: &'a Point) -> Result<()> {
        if let Some(point) = before {
            self.point(store, point)?;
        }
        self.point(store, after)
    }

    fn point(&mut self, store: &Store, point: &'a Point) -> Result<()> {
        if point.git.is_some() {
            return git::verify(point);
        }
        for entry in point.files.values() {
            if self.checked.insert(&entry.sha256) {
                let bytes = store.object(&entry.sha256)?;
                if let Some(slot) = self.retain.get_mut(entry.sha256.as_str()) {
                    *slot = bytes;
                }
            }
        }
        Ok(())
    }

    fn selected<'b>(&'b self, store: &Store, point: &Point, path: &str) -> Result<Option<Cow<'b, [u8]>>> {
        if point.git.is_none() {
            if let Some(bytes) = point.files.get(path).and_then(|entry| self.retain.get(entry.sha256.as_str())) {
                return Ok(Some(Cow::Borrowed(bytes)));
            }
        }
        content(store, point, path).map(|data| data.map(Cow::Owned))
    }
}

fn comparison(req: &Value, store: &Store, before: Option<&Point>, after: &Point) -> Result<Value> {
    let mut changes = states(before, Some(after), false);
    let requested = req["path"].as_str().filter(|path| {
        changes.contains_key(*path) || (req["include_unchanged"] == true && before.is_some_and(|old| {
            comparable(old, after, path) && matches!(
                (old.files.get(*path), after.files.get(*path)), (Some(a), Some(b)) if a.sha256 == b.sha256)
        }))
    });
    if let Some(path) = requested {
        changes.entry(path.to_owned()).or_insert("未变化");
    }
    let path = requested.or_else(|| changes.keys().next().map(String::as_str));
    let mut verify = Verification::default();
    if let Some(path) = path {
        for point in before.into_iter().chain([after]).filter(|point| point.git.is_none()) {
            if let Some(entry) = point.files.get(path) {
                verify.retain.entry(&entry.sha256).or_default();
            }
        }
    }
    // Keep global validation and error precedence, including corruption in other changed files.
    verify.pair(store, before, after)?;
    let mut response = json!({"changes": changes, "path": path});
    describe_limits(&mut response, before, after);
    if let Some(path) = path {
        let old = before.map(|point| verify.selected(store, point, path)).transpose();
        let diff = old.and_then(|old| {
            let new = verify.selected(store, after, path)?;
            text::compare(old.flatten().as_deref(), new.as_deref())
        });
        match diff {
            Ok(diff) => response["diff"] = diff,
            Err(error) => response["diff_error"] = json!(error.message()),
        }
    }
    Ok(response)
}

fn comparable(old: &Point, new: &Point, path: &str) -> bool {
    (old.files.contains_key(path) || new.files.contains_key(path)) &&
        !std::iter::once(path).chain(parents(path)).any(|p| {
            (old.skip_reasons.contains_key(p) || new.skip_reasons.contains_key(p)) && conditional(p)
        })
}

// A limit applies only to an observed regular file. Old ambiguous skips,
// sensitive content and skipped parents never provide evidence of deletion.
fn limited(p: &Point) -> impl Iterator<Item = (&String, u64)> {
    p.skip_reasons.iter().filter_map(|(path, reason)| {
        if !is_relative(path) || !conditional(path) || p.files.contains_key(path) {
            return None;
        }
        crate::storage::info_size(reason).map(|size| (path, size))
    })
}

// Derive the warning from this pair, not from today's project status. A file
// deleted in this round can have been over the limit on its last observation.
pub(crate) fn describe_limits(row: &mut Value, before: Option<&Point>, after: &Point) {
    let mut limits = BTreeMap::<_, String>::new();
    for (side, point) in [("A", before), ("B", Some(after))] {
        let Some(point) = point else { continue };
        for (path, _) in limited(point) {
            if row["changes"].get(path).is_some() {
                limits.entry(path).or_default().push_str(&format!("{side} 页{}。", point.skip_reasons[path]));
            }
        }
    }
    if !limits.is_empty() { row["content_limits"] = json!(limits); }
}

fn absent(p: &Point, path: &str) -> bool {
    !p.files.contains_key(path)
        && !p
            .skipped
            .iter()
            .any(|v| path == v || path.strip_prefix(v).is_some_and(|suffix| suffix.starts_with('/')))
        && !std::iter::once(path)
            .chain(parents(path))
            .any(|v| p.skip_reasons.contains_key(v))
}

pub(crate) fn states(old: Option<&Point>, new: Option<&Point>, include_unchanged: bool) -> States {
    let Some(new) = new else { return BTreeMap::new() };
    let Some(old) = old else {
        return new.files.keys().chain(limited(new).map(|(p,_)|p)).map(|path| (path.clone(), "初始记录")).collect();
    };
    let omitted: BTreeSet<_> = old.skip_reasons.keys().chain(new.skip_reasons.keys())
        .map(String::as_str).filter(|path| conditional(path)).collect();
    let mut result = BTreeMap::new();
    let mut left = old.files.iter().peekable();
    let mut right = new.files.iter().peekable();
    loop {
        let (path, state) = match (left.peek(), right.peek()) {
            (Some((a, _)), Some((b, _))) if a == b => {
                let (path, old) = left.next().unwrap();
                let (_, new) = right.next().unwrap();
                (path, if old.sha256 == new.sha256 { "未变化" } else { "修改" })
            }
            (Some((a, _)), Some((b, _))) if a < b => (left.next().unwrap().0, "删除"),
            (_, Some(_)) => (right.next().unwrap().0, "新增"),
            (Some(_), None) => (left.next().unwrap().0, "删除"),
            (None, None) => break,
        };
        if (include_unchanged || state != "未变化") && !omitted.contains(path.as_str())
            && (omitted.is_empty() || !parents(path).any(|p| omitted.contains(p)))
        {
            result.insert(path.clone(), state);
        }
    }
    for (path, size) in limited(old) {
        if absent(new,path) {
            result.insert(path.clone(),"删除");
        } else if new.files.get(path).is_some_and(|f| f.size!=size) {
            result.insert(path.clone(),"修改");
        }
    }
    for (path, size) in limited(new) {
        if absent(old,path) {
            result.insert(path.clone(),"新增");
        } else if old.files.get(path).map(|f|f.size)
            .or_else(||old.skip_reasons.get(path).and_then(|s|crate::storage::info_size(s)))
            .is_some_and(|old_size|old_size!=size) {
            result.insert(path.clone(),"修改");
        }
    }
    result
}

pub(crate) fn load_rounds(store: &Store) -> Result<Vec<Value>> {
    let Some(bytes) = store.export("rounds.json")? else { return Ok(Vec::new()) };
    let data: Value = decode(&bytes).map_err(|_| ROUND_FORMAT)?;
    if data["schema"] != 1 { return Err(ROUND_FORMAT); }
    data["rounds"].as_array().cloned().ok_or(ROUND_FORMAT)
}

fn optional_str(value: &Value) -> Result<Option<&str>> {
    if value.is_null() { Ok(None) } else { value.as_str().map(Some).ok_or(UNKNOWN) }
}

fn validate(rows: &[Value], points: &BTreeMap<&str, &Point>) -> Result<()> {
    const REQUIRED: [&str; 4] = ["id", "name", "checkpoint", "note"];
    const OPTIONAL: [&str; 7] = ["before", "session_id", "turn_id", "status", "number", "changed_paths", "captured_at"];
    let mut ids = BTreeSet::new();
    let mut numbers = BTreeSet::new();
    let mut sources = BTreeSet::new();
    let mut manual = BTreeSet::new();
    for row in rows {
        let map = row.as_object().ok_or(ROUND_FORMAT)?;
        if REQUIRED.iter().any(|key| !map.contains_key(*key))
            || map.keys().any(|key| !REQUIRED.contains(&key.as_str()) && !OPTIONAL.contains(&key.as_str())) {
            return Err(ROUND_FORMAT);
        }
        let id = row["id"].as_str().ok_or(Error::Message("轮次编号无效或重复"))?;
        let id = id.strip_prefix("urn:uuid:").unwrap_or(id).trim_matches(['{', '}']).replace('-', "").to_ascii_lowercase();
        if !hex(&id, 32) || !ids.insert(id) { return Err(Error::Message("轮次编号无效或重复")); }
        if !row["name"].as_str().is_some_and(|name| !name.trim().is_empty() && name.chars().count() <= 40) {
            return Err(Error::Message("轮次名称需为1至40字"));
        }
        if !row["note"].as_str().is_some_and(|note| note.chars().count() <= 200) {
            return Err(Error::Message("说明最多200字"));
        }
        if let Some(number) = map.get("number") {
            if !number.as_u64().is_some_and(|n| n > 0 && numbers.insert(n)) {
                return Err(Error::Message("项目轮次序号无效或重复"));
            }
        }
        if let Some(status) = map.get("status") {
            if !matches!(status.as_str(), Some("initial" | "completed" | "overlap" | "interrupted" | "external" | "manual" | "incomplete")) {
                return Err(Error::Message("任务状态无效"));
            }
        }
        if ["session_id", "turn_id", "captured_at"].iter().any(|field| optional_str(&row[field]).is_err()) {
            return Err(Error::Message("任务来源或时间无效"));
        }
        if let Some(changes) = map.get("changed_paths") {
            if !changes.as_object().is_some_and(|paths| paths.iter().all(|(p, s)| {
                is_relative(p) && matches!(s.as_str(), Some("新增" | "修改" | "删除" | "初始记录"))
            })) { return Err(Error::Message("任务变更路径或状态无效")); }
        }
        if !row["checkpoint"].is_null() {
            let point = row["checkpoint"].as_str().and_then(|id| points.get(id))
                .ok_or(Error::Message("关联检查点不存在"))?;
            sources.insert(&point.source);
            if !point.auto { manual.insert(point.scope()); }
            if !row["before"].is_null() && !row["before"].as_str().and_then(|id| points.get(id))
                .is_some_and(|before| before.scope() == point.scope()) {
                return Err(Error::Message("任务前序不存在或工程与范围不一致"));
            }
        } else if !row["before"].is_null() {
            return Err(Error::Message("任务缺少结束检查点"));
        }
    }
    if sources.len() > 1 || manual.len() > 1 {
        return Err(Error::Message("同一组轮次只能关联同一工程和取样范围"));
    }
    Ok(())
}

struct Lineage<'a> {
    identities: Vec<Vec<Value>>,
    present: Vec<&'a str>,
    tracks: Vec<Value>,
}

fn lineage<'a>(columns: &'a [Column], pairs: &'a [Vec<moves::Pair>]) -> Lineage<'a> {
    let mut known = BTreeMap::new();
    let mut tracks: Vec<BTreeMap<usize, &str>> = Vec::new();
    let mut identities = Vec::new();
    let mut current = BTreeSet::new();
    let mut present = Vec::new();
    let mut latest: Option<usize> = None;

    for (index, column) in columns.iter().enumerate() {
        let mut entries = Vec::new();
        identities.push(Vec::new());
        let Some(after) = column.after else { continue };
        let last = index.checked_sub(1).map(|i| &columns[i]);
        let continuous = last.zip(column.adjacent).filter(|(last, start)| {
            column.missing.is_empty() && last.missing.is_empty() && last.after.is_some_and(|p| p.id == start.id)
        }).and_then(|(last, _)| last.after);
        let links: BTreeMap<_, _> = pairs[index].iter().filter(|p| p.kind != "candidate")
            .flat_map(|pair| [(pair.old.as_str(), pair), (pair.new.as_str(), pair)]).collect();
        for (path, status) in &column.states {
            let path = path.as_str();
            let moved = links.get(path);
            if moved.is_some_and(|pair| path == pair.old) { continue; }
            let old = moved.map(|pair| pair.old.as_str()).unwrap_or(path);
            let key = (after.id.as_str(), path);
            let before = column.before;
            let mut id = (*status != "删除").then(|| known.get(&key).copied()).flatten();
            if id.is_none() && column.missing.is_empty() && (*status != "新增" || moved.is_some()) {
                if let Some(before) = before {
                    id = known.get(&(before.id.as_str(), old)).copied();
                    if id.is_none() {
                        if let Some(last) = continuous {
                            if before.files.get(old).zip(last.files.get(old)).is_some_and(|(a,b)| a.sha256 == b.sha256) {
                                id = known.get(&(last.id.as_str(), old)).copied();
                            }
                        }
                    }
                }
            }
            let id = id.unwrap_or_else(|| { tracks.push(BTreeMap::new()); tracks.len() - 1 });
            tracks[id].insert(index, path);
            entries.push(json!({"path": old, "key": id}));
            if moved.is_some() {
                entries.push(json!({"path": path, "key": id}));
            }
            if *status != "删除" && !column.missing.contains(after.id.as_str()) {
                known.insert(key, id);
            }
        }
        identities[index] = entries;
        if !column.missing.contains(after.id.as_str())
            && latest.is_none_or(|i| after.captured_at >= columns[i].after.unwrap().captured_at) {
            present = after.files.keys().chain(limited(after).map(|(p,_)|p)).map(String::as_str).collect();
            current = present.iter().filter_map(|p| known.get(&(after.id.as_str(), *p)).copied()).collect();
            latest = Some(index);
        }
    }
    let tracks = tracks.iter().enumerate().map(|(id, track)| {
        let active = current.contains(&id);
        let label = if active { latest.and_then(|i| track.get(&i).copied()) } else { None };
        json!({"label": label.unwrap_or_else(|| track.last_key_value().unwrap().1),
            "cells": track, "current": active})
    }).collect();
    Lineage { identities, present, tracks }
}
