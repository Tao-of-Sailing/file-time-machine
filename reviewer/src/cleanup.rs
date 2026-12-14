// Only a standalone home window owns a Session. Neither a book, a browser,
// nor a host tool can supply paths or perform cleanup.
pub(crate) mod inventory;
use crate::desktop;
use ftm_reader::storage::{
    installation as disk,
    uninstall::{Purge, Records},
};
use inventory::{local, Codex, Files, Sources};
use semver::Version;
use serde_json::{json, Value};
use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, String>;
const NAME: &str = "file-time-machine";
const MARKET: &str = "file-time-machine-local";
const ID: &str = "file-time-machine@file-time-machine-local";
const CHANGED: &str = "卸载范围已经变化，请重新检查再继续。";

// The older per-host “解除接入” buttons must observe the same busy guard.
pub fn guard_disconnect(confirmed: &Value) -> Result<Option<Records>> {
    if confirmed["operation"] != "disconnect" {
        return Ok(None);
    }
    let host = match confirmed["host"].as_str() {
        Some(id @ ("codex" | "antigravity")) => id,
        _ => return Err(CHANGED.into()),
    };
    let records = local(Records::lock())?;
    desktop::profile()?.connections(host)?;
    Ok(Some(records))
}

#[derive(PartialEq)]
pub struct Profile {
    pub home: PathBuf,
    pub codex: PathBuf,
    pub base: PathBuf,
    pub version: Version,
    pub app: PathBuf,
    pub other: Option<PathBuf>,
    pub windows: bool,
}

struct Plan {
    profile: Profile,
    codex: Result<Codex>,
    ag: Result<Files>,
    sources: Result<Sources>,
    caches: [Result<Files>; 2],
    application: Result<Files>,
    history: Result<Value>,
    preference: Result<Files>,
}
#[derive(Clone, Copy, PartialEq)]
struct Choice {
    codex: bool,
    ag: bool,
    reset: bool,
    app: bool,
    purge: bool,
}
impl Choice {
    fn from(req: &Value) -> Result<Self> {
        let mode = req["mode"].as_str().ok_or(CHANGED)?;
        if !matches!(mode, "plugins" | "reset" | "app" | "purge") {
            return Err(CHANGED.into());
        }
        let reset = mode != "plugins";
        let codex = reset || req["codex"] == true;
        let ag = reset || req["antigravity"] == true;
        if !codex && !ag {
            return Err("请先选择要卸载的插件。".into());
        }
        Ok(Self {
            codex,
            ag,
            reset,
            app: matches!(mode, "app" | "purge"),
            purge: mode == "purge",
        })
    }
}

fn checked<T>(value: &Result<T>) -> Result<&T> {
    value.as_ref().map_err(Clone::clone)
}
fn same<T: PartialEq>(old: &Result<T>, new: &Result<T>) -> Result<()> {
    if checked(old)? != checked(new)? {
        return Err(CHANGED.into());
    }
    Ok(())
}

fn language_file(profile: &Profile) -> Result<Files> {
    let path = profile.base.join(ftm_reader::storage::language::FILE);
    let mut files = Files::default();
    if let Some(bytes) = local(disk::bytes(&path))? {
        if !matches!(bytes.as_slice(), b"\"en\"" | b"\"zh-CN\"") {
            return Err("无法核对界面语言偏好文件，已保留。".into());
        }
        files.add_bytes(&path, &bytes);
    }
    Ok(files)
}

impl Plan {
    fn inspect(records: &Records) -> Result<Self> {
        let profile = desktop::profile()?;
        Ok(Self {
            codex: profile.codex(),
            ag: profile.ag(),
            sources: profile.sources(),
            caches: [profile.connections("codex"), profile.connections("antigravity")],
            application: desktop::application(&profile),
            history: local(records.summary()),
            preference: language_file(&profile),
            profile,
        })
    }
    fn menu(&self) -> Value {
        let issue = |e: Option<&String>| e.cloned().unwrap_or_default();
        let codex = self.codex.as_ref().is_ok_and(Codex::connected);
        let ag = self.ag.as_ref().is_ok_and(|files| !files.is_empty());
        // Count installed payloads and history separately from the new backup.
        // Ignore directory metadata, shared indexes and host configuration.
        let reclaim = self.history.as_ref().ok().map(|h| {
            let mut bytes = h["freed"].as_u64().unwrap_or_default();
            let mut lower_bound = h["lower_bound"] == true;
            for files in [
                self.codex.as_ref().map(|c| &c.cache),
                self.ag.as_ref(),
                self.sources.as_ref().map(|s| &s.files),
                self.application.as_ref(),
                self.preference.as_ref(),
                self.caches[0].as_ref(),
                self.caches[1].as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                files.reclaimable(&mut bytes, &mut lower_bound)
            }
            json!({"bytes":bytes,"lower_bound":lower_bound})
        });
        json!({"codex":codex,"antigravity":ag,"application":self.profile.app,
        "reclaim":reclaim,
        "other":self.profile.other.as_ref().filter(|p|p.is_dir()),"history":self.history.as_ref().ok(),
        "issues":{
            "codex":issue(self.codex.as_ref().err().or(self.caches[0].as_ref().err())),
            "antigravity":issue(self.ag.as_ref().err().or(self.caches[1].as_ref().err())),
            "reset":issue(self.sources.as_ref().err()),"app":issue(self.application.as_ref().err()),
            "purge":issue(self.history.as_ref().err().or(self.preference.as_ref().err()))
        }})
    }
    fn check(&self, c: Choice, fresh: &Self) -> Result<()> {
        if self.profile != fresh.profile {
            return Err(CHANGED.into());
        }
        if c.codex {
            same(&self.codex, &fresh.codex)?;
            if !c.reset && !checked(&self.codex)?.connected() {
                return Err(CHANGED.into());
            }
            same(&self.caches[0], &fresh.caches[0])?;
        }
        if c.ag {
            same(&self.ag, &fresh.ag)?;
            if !c.reset && checked(&self.ag)?.is_empty() {
                return Err(CHANGED.into());
            }
            same(&self.caches[1], &fresh.caches[1])?;
        }
        if c.reset {
            same(&self.sources, &fresh.sources)?;
        }
        if c.app {
            same(&self.application, &fresh.application)?;
        }
        if c.purge {
            same(&self.history, &fresh.history)?;
            same(&self.preference, &fresh.preference)?;
        }
        Ok(())
    }
    fn preflight(&self, c: Choice) -> Result<()> {
        self.check(c, self)?;
        if c.codex {
            checked(&self.codex)?.cache.preflight()?;
        }
        if c.ag {
            checked(&self.ag)?.preflight()?;
        }
        if c.reset {
            checked(&self.sources)?.preflight(&self.profile)?;
            for cache in &self.caches {
                checked(cache)?.preflight()?;
            }
        }
        if c.purge {
            checked(&self.preference)?.preflight()?;
        }
        if c.app {
            desktop::check_application(&self.profile)?;
            checked(&self.application)?.preflight()?;
        }
        Ok(())
    }
    fn apply(&self, c: Choice, purge: Option<&Purge<'_>>) -> Result<()> {
        let p = &self.profile;
        if c.codex {
            p.disconnect_codex(checked(&self.codex)?)?;
        }
        if c.ag {
            same(&self.ag, &p.ag())?;
            checked(&self.ag)?.remove()?;
            if !p.ag()?.is_empty() {
                return Err("Antigravity 接入仍未解除。".into());
            }
        }
        if c.reset {
            p.clear_sources(checked(&self.sources)?)?;
            for (i, host) in ["codex", "antigravity"].iter().enumerate() {
                same(&self.caches[i], &p.connections(host))?;
                checked(&self.caches[i])?.remove()?;
                if !p.connections(host)?.is_empty() {
                    return Err("仍有连接缓存，请重试。".into());
                }
            }
            let _ = disk::empty(&p.base.join("connections"));
        }
        if c.app {
            desktop::check_application(p)?;
            same(&self.application, &desktop::application(p))?;
            if let Some(purge) = purge {
                local(purge.recheck())?;
                same(&self.preference, &language_file(p))?;
                checked(&self.preference)?.remove()?;
            }
            desktop::remove_application(p, checked(&self.application)?)?;
            let _ = disk::empty(&p.base);
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Session {
    offered: Option<Plan>,
    selected: Option<Choice>,
    pub removed: bool,
}

impl Session {
    pub fn handle(&mut self, req: &Value, choose: impl FnOnce() -> Option<PathBuf>) -> Result<Value> {
        if self.removed {
            return Err("应用已经移除，请退出此窗口。".into());
        }
        match req["op"].as_str() {
            Some("cleanup_plan") => {
                self.selected = None;
                self.offered = None;
                let offer = Plan::inspect(&local(Records::lock())?)?;
                let menu = offer.menu();
                self.offered = Some(offer);
                Ok(menu)
            }
            Some("cleanup_cancel") => {
                self.offered = None;
                self.selected = None;
                Ok(Value::Null)
            }
            Some("cleanup_review") => {
                self.selected = None;
                #[cfg(windows)]
                if desktop::review_mode().is_some_and(|mode| req["mode"] != mode) {
                    return Err(CHANGED.into());
                }
                let choice = Choice::from(req)?;
                let plan = self.offered.as_ref().ok_or(CHANGED)?;
                plan.check(choice, plan)?;
                #[cfg(windows)]
                if choice.app && desktop::handoff(choice.purge)? {
                    return Ok(json!({"handoff":true}));
                }
                self.selected = Some(choice);
                Ok(Value::Null)
            }
            Some("cleanup_apply") => {
                let c = self.selected.take().ok_or(CHANGED)?;
                let plan = self.offered.take().ok_or(CHANGED)?;
                if req["confirm"] != true
                    || c != Choice::from(req)?
                    || c.purge && (req["irreversible"] != true || !req["backup"].is_boolean())
                {
                    return Err(CHANGED.into());
                }
                let destination = if c.purge && req["backup"] == true {
                    let Some(path) = choose() else {
                        return Ok(json!({"cancelled":true}));
                    };
                    if path.starts_with(&plan.profile.base)
                        || path.starts_with(&plan.profile.codex)
                        || path.starts_with(plan.profile.home.join(".gemini"))
                        || path.starts_with(&plan.profile.app)
                    {
                        return Err("请选择安装目录和客户端配置以外的位置。".into());
                    }
                    Some(path)
                } else {
                    None
                };
                let records = local(Records::lock())?;
                plan.check(c, &Plan::inspect(&records)?)?;
                plan.preflight(c)?;
                let purge = if c.purge {
                    Some(local(
                        records.prepare(checked(&plan.history)?, destination.as_deref()),
                    )?)
                } else {
                    None
                };
                let backup = purge.as_ref().and_then(|p| p.backup.clone());
                if let Some(purge) = &purge {
                    plan.check(c, &Plan::inspect(&records)?)?;
                    local(purge.recheck())?;
                }
                let result = plan.apply(c, purge.as_ref()).and_then(|()| {
                    if let Some(purge) = purge {
                        local(purge.remove())?;
                    }
                    Ok(())
                });
                if let Err(reason) = result {
                    let mut left = vec![];
                    let p = &plan.profile;
                    if c.codex && !p.codex().is_ok_and(|v| !v.connected()) {
                        left.push("Codex")
                    }
                    if c.ag && !p.ag().is_ok_and(|v| v.is_empty()) {
                        left.push("Antigravity Desktop")
                    }
                    if c.reset
                        && (!p.sources().is_ok_and(|v| v.files.is_empty())
                            || ["codex", "antigravity"]
                                .iter()
                                .any(|host| !p.connections(host).is_ok_and(|v| v.is_empty())))
                    {
                        left.push("接入资源")
                    }
                    if c.app && p.app.try_exists().unwrap_or(true) {
                        left.push("应用")
                    }
                    if c.purge && !records.summary().is_ok_and(|v| v["bytes"] == 0) {
                        left.push("本机历史")
                    }
                    let residue = if left.is_empty() {
                        String::new()
                    } else {
                        format!(" 仍需核对 {}。", left.join("、"))
                    };
                    let saved = backup
                        .map(|path| format!(" 备份在 {}。", path.display()))
                        .unwrap_or_default();
                    return Err(format!("未完成。{reason}{residue}{saved}"));
                }
                self.removed = c.app;
                Ok(json!({"removed":c.app,"purged":c.purge,"backup":backup}))
            }
            _ => Err(CHANGED.into()),
        }
    }
}
