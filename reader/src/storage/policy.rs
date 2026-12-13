//! App preferences live next to project stores. Quotas apply to new automatic
//! payloads, never to bytes already kept, nor to mandatory audit metadata.
use super::{open_root, project, project_ids, stored_bytes};
use crate::fs_at::{self, Dir};
use crate::publish;
use crate::store::{decode, hex, read_file, Error, Result, Store};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io;

const SETTINGS: &str = "storage-policy.json";
const MB: u64 = 1_000_000;
const BAD: Error = Error::Message("请核对存储策略。单文件为 1–500 MB，其他限额为 0–100000000 MB。");

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub(super) struct Policy {
    file: u64,
    task: u64,
    project: u64,
    pub(super) notify: u64,
    stop: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            file: 50,
            task: 500,
            project: 0,
            notify: 5000,
            stop: false,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {
    defaults: Policy,
    pub(super) projects: BTreeMap<String, Policy>,
    pub(super) total: u64,
    reserve: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            defaults: Policy::default(),
            projects: BTreeMap::new(),
            total: 0,
            reserve: 512,
        }
    }
}

impl Settings {
    fn validate(self) -> Result<Self> {
        let ok = |n| n <= 100_000_000;
        if !ok(self.total)
            || !ok(self.reserve)
            || self.projects.keys().any(|s| !hex(s, 64))
            || self
                .projects
                .values()
                .chain([&self.defaults])
                .any(|p| !(1..=500).contains(&p.file) || !ok(p.task) || !ok(p.project) || !ok(p.notify))
        {
            return Err(BAD);
        }
        Ok(self)
    }

    pub(super) fn load(root: &Dir) -> Result<Self> {
        match read_file(root, SETTINGS) {
            Ok(data) => decode::<Self>(&data)?.validate(),
            Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub(super) fn for_project(&self, id: &str) -> Policy {
        self.projects.get(id).copied().unwrap_or(self.defaults)
    }
}

pub(super) fn save(request: &Value) -> Result<Value> {
    let settings = serde_json::from_value::<Settings>(request["settings"].clone())
        .map_err(|_| BAD)?
        .validate()?;
    let root = open_root(true)?.ok_or(BAD)?;
    fs_at::lock(&root, true, None)?;
    let previous = Settings::load(&root)?;
    if request["previous"] != json!(previous) {
        return Err(Error::Message("存储策略已变化，请刷新后再保存"));
    }
    for id in settings.projects.keys() {
        if !previous.projects.contains_key(id) {
            project(&root, id)?;
        }
    }
    publish::replace_json(&root, SETTINGS, &settings)?;
    Ok(json!(settings))
}

pub(crate) struct Budget {
    policy: Policy,
    capacity: u64,
    used: u64,
    total_left: u64,
    free: u64,
    reserve: u64,
}

impl Budget {
    // Call only while holding the recording root lock.
    pub(crate) fn load(store: &Store) -> Result<Self> {
        let root = open_root(false)?.ok_or(BAD)?;
        let settings = Settings::load(&root)?;
        let id = store.path.file_name().and_then(|n| n.to_str()).ok_or(BAD)?;
        let policy = settings.for_project(id);
        let mut project_size = 0u64;
        let mut all = 0u64;
        if settings.total != 0 {
            for name in project_ids(&root)? {
                let size = stored_bytes(&project(&root, &name)?)?;
                if name == id {
                    project_size = size;
                }
                all = all.saturating_add(size);
            }
        } else if policy.project != 0 {
            project_size = stored_bytes(store)?;
        }
        let left = |limit: u64, used| {
            if limit == 0 {
                u64::MAX
            } else {
                (limit * MB).saturating_sub(used)
            }
        };
        Ok(Self {
            policy,
            capacity: left(policy.project, project_size),
            used: 0,
            total_left: left(settings.total, all),
            free: fs_at::free_bytes(&root)?,
            reserve: settings.reserve * MB,
        })
    }

    fn limit(&self, reason: &str, size: u64) -> Result<Option<String>> {
        if self.policy.stop {
            return Err(Error::Changed(format!(
                "{reason}。本次未归档，请调整存储策略后重试。"
            )));
        }
        Ok(Some(format!("仅记录信息 · 未保存原文（{reason}，{size} 字节）")))
    }

    pub(crate) fn file_limit(&self, size: u64) -> Result<Option<String>> {
        if size > self.policy.file * MB {
            return self.limit(&format!("单文件超过 {} MB", self.policy.file), size);
        }
        Ok(None)
    }

    pub(crate) fn charge(&mut self, original: u64, bytes: u64) -> Result<Option<String>> {
        let next = self.used.saturating_add(bytes);
        if self.policy.task > 0 && next > self.policy.task * MB {
            return self.limit("单任务限额", original);
        }
        if next > self.capacity {
            return self.limit("单工程限额", original);
        }
        if next > self.total_left {
            return self.limit("全局限额", original);
        }
        let blocks = bytes.div_ceil(4096) * 4096;
        if self.free < self.reserve + blocks {
            return self.limit("磁盘余量不足", original);
        }
        self.free -= blocks;
        self.used = next;
        Ok(None)
    }
}

pub(crate) fn info_size(reason: &str) -> Option<u64> {
    reason
        .strip_prefix("仅记录信息 · 未保存原文（")?
        .strip_suffix(" 字节）")?
        .rsplit_once('，')?
        .1
        .parse()
        .ok()
}
