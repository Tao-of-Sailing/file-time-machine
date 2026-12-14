// All roots and file names come from this application, never the webview.
// An unrecognised subtree is never moved or recursively deleted.
use super::{Profile, Result, ID, MARKET, NAME};
use ftm_reader::{sha256, storage::installation as disk};
use semver::Version;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

const INVALID: &str = "安装来源不符，或包含其他内容。请先核对，已保留原文件。";
const INDEX: &str = ".agents/plugins/marketplace.json";
const CACHE: &str = "plugins/cache/file-time-machine-local/file-time-machine";
pub const PLUGIN_FILES: [&str; 5] = [
    ".codex-plugin/plugin.json",
    ".mcp.json",
    "hooks/hooks.json",
    "launcher.html",
    "skills/task-history/SKILL.md",
];
const AG_FILES: [&str; 6] = [
    ".file-time-machine",
    "plugin.json",
    "mcp_config.json",
    "hooks.json",
    "assets/icon.png",
    "skills/task-history/SKILL.md",
];

pub fn local<T>(r: std::result::Result<T, ftm_reader::Error>) -> Result<T> {
    r.map_err(|e| match e {
        ftm_reader::Error::Io(_) => "无法核对文件。请检查权限、占用或链接后重试。".into(),
        _ => e.message().to_owned(),
    })
}
pub fn items(p: &Path) -> Result<Vec<String>> {
    Ok(local(disk::items(p))?.unwrap_or_default())
}
pub fn read(p: &Path) -> Result<Vec<u8>> {
    local(disk::bytes(p))?.ok_or(INVALID.into())
}
fn parse(data: &[u8]) -> Result<Value> {
    serde_json::from_slice(data).map_err(|_| INVALID.into())
}
fn version(s: &str, current: &Version) -> Result<Version> {
    let v = Version::parse(s).map_err(|_| INVALID)?;
    if v > *current {
        return Err("有更新的安装，请从新版应用中操作。".into());
    }
    Ok(v)
}

#[derive(Default, PartialEq)]
pub struct Files {
    files: BTreeMap<PathBuf, String>,
    dirs: BTreeSet<PathBuf>,
}
impl Files {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.dirs.is_empty()
    }

    pub fn add(&mut self, path: &Path) -> Result<()> {
        self.add_bytes(path, &read(path)?);
        Ok(())
    }

    pub(super) fn add_bytes(&mut self, path: &Path, bytes: &[u8]) {
        self.files.insert(path.to_owned(), sha256(bytes));
    }

    pub fn tree(&mut self, root: &Path, allowed: &[&str]) -> Result<()> {
        let mut stack = vec![root.to_owned()];
        while let Some(dir) = stack.pop() {
            let names = local(disk::items(&dir))?.ok_or(INVALID)?;
            self.dirs.insert(dir.clone());
            for name in names {
                let path = dir.join(name);
                let rel = path.strip_prefix(root).map_err(|_| INVALID)?;
                if allowed.iter().any(|n| Path::new(n) == rel) {
                    self.add(&path)?;
                } else if allowed.iter().any(|n| Path::new(n).starts_with(rel)) {
                    stack.push(path);
                } else {
                    return Err(format!("{} 包含额外文件，请先移出或核对。", root.display()));
                }
            }
        }
        Ok(())
    }

    pub fn preflight(&self) -> Result<()> {
        for p in self.dirs.iter().chain(self.files.keys()) {
            local(disk::preflight(p)).map_err(|e| format!("{e} 仍保留 {}", p.display()))?
        }
        Ok(())
    }

    pub fn reclaimable(&self, bytes: &mut u64, lower_bound: &mut bool) {
        for path in self.files.keys() {
            match disk::reclaimable(path) {
                Ok(Some(size)) => *bytes += size,
                _ => *lower_bound = true,
            }
        }
    }

    pub fn remove(&self) -> Result<()> {
        for (path, hash) in &self.files {
            local(disk::remove(path, hash)).map_err(|e| format!("{e} 仍需清理 {}", path.display()))?;
        }
        for path in self.dirs.iter().rev() {
            local(disk::empty(path)).map_err(|e| format!("{e} 仍需清理 {}", path.display()))?;
        }
        Ok(())
    }
}

#[derive(PartialEq)]
pub struct Codex {
    registered: bool,
    pub(super) cache: Files,
}
impl Codex {
    pub fn connected(&self) -> bool {
        self.registered || !self.cache.is_empty()
    }
}
#[derive(PartialEq)]
pub struct Sources {
    pub(super) files: Files,
    index: Option<Value>,
    registered: bool,
    shared: bool,
}

impl Sources {
    pub fn preflight(&self, p: &Profile) -> Result<()> {
        if self.index.is_some() {
            local(disk::preflight(&p.base.join("marketplace").join(INDEX)))?;
        }
        self.files.preflight()
    }
}

impl Profile {
    fn config(&self) -> Result<toml::Table> {
        let text = local(disk::bytes(&self.codex.join("config.toml")))?.unwrap_or_default();
        let data = std::str::from_utf8(&text)
            .ok()
            .and_then(|s| s.parse::<toml::Table>().ok())
            .ok_or("无法解析 Codex 配置，请先核对。")?;
        if let Some(m) = data.get("marketplaces").and_then(|v| v.get(MARKET)) {
            let source = m.get("source").and_then(|v| v.as_str()).ok_or(INVALID)?;
            let market = self.base.join("marketplace");
            #[cfg(windows)]
            let matches = source
                .strip_prefix(r"\\?\")
                .unwrap_or(source)
                .eq_ignore_ascii_case(&market.to_string_lossy());
            #[cfg(not(windows))]
            let matches = Path::new(source) == market;
            if !matches || m.get("source_type").and_then(|v| v.as_str()) != Some("local") {
                return Err("同名市场指向其他位置，未修改 Codex。".into());
            }
        }
        Ok(data)
    }
    fn codex_files(&self, parent: &Path, prefix: &str) -> Result<Files> {
        let mut files = Files::default();
        for name in items(parent)? {
            let Some(s) = name.strip_prefix(prefix) else {
                continue;
            };
            let v = version(s, &self.version)?;
            let root = parent.join(&name);
            files.tree(&root, &PLUGIN_FILES)?;
            let manifest = parse(&read(&root.join(PLUGIN_FILES[0]))?)?;
            let mcp = parse(&read(&root.join(".mcp.json"))?)?;
            let server = &mcp["mcpServers"]["history"];
            if manifest["name"] != NAME
                || manifest["version"] != s
                || mcp["mcpServers"].as_object().map(|v| v.len()) != Some(1)
                || server["args"] != json!(["--mcp"])
                || !self.owns(&server["command"], &v)
            {
                return Err(INVALID.into());
            }
            #[cfg(target_os = "macos")]
            if !self.windows {
                crate::mac::verify_plugin(&self.home, &root, s)?;
            }
            #[cfg(any(windows, test))]
            if self.windows {
                crate::win_setup::verify_plugin(self, &root, &v)?;
            }
        }
        Ok(files)
    }
    pub fn codex(&self) -> Result<Codex> {
        let config = self.config()?;
        let registered = config.get("plugins").and_then(|p| p.get(ID)).is_some();
        let cache = self.codex_files(&self.codex.join(CACHE), "")?;
        // A registration without either the local cache or an identifiable
        // source must be reviewed in Codex, never guessed from its short name.
        if registered && cache.is_empty() && self.sources()?.files.is_empty() {
            return Err(INVALID.into());
        }
        Ok(Codex { registered, cache })
    }
    pub fn sources(&self) -> Result<Sources> {
        let config = self.config()?;
        let registered = config.get("marketplaces").and_then(|m| m.get(MARKET)).is_some();
        let market = self.base.join("marketplace");
        let index = local(disk::bytes(&market.join(INDEX)))?
            .map(|data| parse(&data))
            .transpose()?;
        let mut shared = config
            .get("plugins")
            .and_then(|p| p.as_table())
            .is_some_and(|p| p.keys().any(|s| s != ID && s.ends_with(&format!("@{MARKET}"))));
        if let Some(data) = &index {
            if data["name"] != MARKET {
                return Err(INVALID.into());
            }
            for item in data["plugins"].as_array().ok_or(INVALID)? {
                if item["name"] != NAME {
                    shared = true;
                    continue;
                }
                if item["source"]["source"] != "local" {
                    return Err(INVALID.into());
                }
                let s = item["source"]["path"]
                    .as_str()
                    .and_then(|v| v.strip_prefix("./plugins/file-time-machine-"))
                    .ok_or(INVALID)?;
                version(s, &self.version)?;
            }
        }
        let files = self.codex_files(&market.join("plugins"), "file-time-machine-")?;
        Ok(Sources {
            files,
            index,
            registered,
            shared,
        })
    }

    pub fn ag(&self) -> Result<Files> {
        let root = self.home.join(".gemini/config/plugins").join(NAME);
        let mut files = Files::default();
        if local(disk::items(&root))?.is_none() {
            return Ok(files);
        }
        files.tree(&root, &AG_FILES)?;
        let data = parse(&read(&root.join("plugin.json"))?)?;
        let v = version(data["version"].as_str().ok_or(INVALID)?, &self.version)?;
        let mcp = parse(&read(&root.join("mcp_config.json"))?)?;
        let server = &mcp["mcpServers"]["history"];
        if read(&root.join(AG_FILES[0]))? != crate::connections::OWNER
            || data["name"] != NAME
            || mcp["mcpServers"].as_object().map(|v| v.len()) != Some(1)
            || server["args"] != json!(["--antigravity-mcp"])
            || !self.owns(&server["command"], &v)
        {
            return Err(INVALID.into());
        }
        let hooks = parse(&read(&root.join("hooks.json"))?)?;
        let command = crate::connections::ag_command(
            Path::new(server["command"].as_str().ok_or(INVALID)?),
            self.windows.then_some(&v),
        )?;
        let events = ["SessionStart", "PreInvocation", "PostInvocation", "Stop"];
        let group = hooks[NAME].as_object().ok_or(INVALID)?;
        if hooks.as_object().ok_or(INVALID)?.len() != 1
            || !hooks[NAME]["enabled"].is_boolean()
            || group.len() != events.len() + 1
            || !events.iter().all(|&e| {
                let list = &hooks[NAME][e];
                list.as_array().is_some_and(|items| items.len() == 1)
                    && list[0]["type"] == "command"
                    && list[0]["command"] == command
            })
        {
            return Err(INVALID.into());
        }
        Ok(files)
    }

    fn owns(&self, cmd: &Value, v: &Version) -> bool {
        if self.windows {
            cmd == &json!(self.base.join("app").join(v.to_string()).join("文件时光机.exe"))
        } else {
            std::iter::once(&self.app)
                .chain(self.other.iter())
                .any(|p| cmd == &json!(p.join("Contents/MacOS/ftm-review")))
        }
    }

    pub fn connections(&self, host: &str) -> Result<Files> {
        let parent = self.base.join("connections");
        let mut caches = Files::default();
        for name in items(&parent)? {
            let Some(tail) = name.strip_prefix(&format!("{host}-")) else {
                continue;
            };
            let Some((volume, file)) = tail.split_once('-') else {
                continue;
            };
            if volume.parse::<u64>().is_err() || file.parse::<u64>().is_err() {
                continue;
            }
            let path = parent.join(name);
            let mut allowed = vec!["hook", "saved", "error", "mcp/stdio"];
            let keys = items(&path)?;
            for key in &keys {
                if key == "mcp" {
                    let lease = path.join("mcp/stdio");
                    if items(&path.join("mcp"))?.iter().any(|s| s == "stdio") && !local(disk::idle(&lease))? {
                        return Err(format!(
                            "{} 仍在连接。请等任务结束，退出该客户端后重试。",
                            if host == "codex" {
                                "Codex"
                            } else {
                                "Antigravity Desktop"
                            }
                        ));
                    }
                } else if matches!(key.as_str(), "hook" | "saved" | "error") {
                    if !parse(&read(&path.join(key))?)?.is_i64() {
                        return Err(INVALID.into());
                    }
                } else if host == "antigravity" && key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())
                {
                    let data = parse(&read(&path.join(key))?)?;
                    if !data["updated"].is_i64() || !data["multiple"].is_boolean() {
                        return Err(INVALID.into());
                    }
                    allowed.push(key.as_str());
                }
            }
            caches.tree(&path, &allowed)?;
        }
        Ok(caches)
    }
    pub fn disconnect_codex(&self, before: &Codex) -> Result<()> {
        if &self.codex()? != before {
            return Err(crate::connections::CHANGED.into());
        }
        if before.registered {
            crate::desktop::unregister(false)?;
        }
        let remaining = self.codex()?;
        if remaining.registered {
            return Err("Codex 仍已注册。请在 Codex 中移除插件后重试。".into());
        }
        if !remaining
            .cache
            .files
            .iter()
            .all(|(p, v)| before.cache.files.get(p) == Some(v))
        {
            return Err(INVALID.into());
        }
        remaining.cache.remove()?;
        if self.codex()?.connected() {
            return Err("Codex 仍有插件缓存，请重试。".into());
        }
        Ok(())
    }

    pub fn clear_sources(&self, before: &Sources) -> Result<()> {
        let mut current = self.sources()?;
        if current.index != before.index
            || current.files != before.files
            || current.registered != before.registered
            || current.shared != before.shared
        {
            return Err(INVALID.into());
        }
        let market = self.base.join("marketplace");
        let file = market.join(INDEX);
        if !current.shared && current.registered {
            crate::desktop::unregister(true)?;
            current = self.sources()?;
            if current.registered
                || current.files != before.files
                || current.index != before.index
                || current.shared
            {
                return Err("Codex 本地市场仍需核对。".into());
            }
        }
        if let Some(index) = &current.index {
            if current.shared {
                let mut next = index.clone();
                next["plugins"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|p| p["name"] != NAME);
                if next != *index {
                    local(disk::update_marketplace(&file, index, &next))?;
                }
            } else {
                let data = read(&file)?;
                if parse(&data)? != *index {
                    return Err(INVALID.into());
                }
                local(disk::remove(&file, &sha256(&data)))?;
            }
        }
        current.files.remove()?;
        for dir in [
            self.codex.join(CACHE),
            self.codex.join(CACHE).parent().unwrap().to_owned(),
            market.join("plugins"),
            market.join(".agents/plugins"),
            market.join(".agents"),
            market,
        ] {
            let _ = disk::empty(&dir); // Only empty, dedicated parents. Keep unrelated plugins.
        }
        let left = self.sources()?;
        if !left.files.is_empty()
            || left
                .index
                .is_some_and(|v| v["plugins"].as_array().unwrap().iter().any(|p| p["name"] == NAME))
        {
            return Err("仍有文件时光机安装源。请检查后重试。".into());
        }
        Ok(())
    }
}
