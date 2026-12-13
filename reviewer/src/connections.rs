// Shared by the two standalone installers. Only a confirmed action can
// publish a plugin. Neither MCP transport can call these operations.
use semver::Version;
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, io, path::{Path, PathBuf}};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
#[cfg(target_os="macos")]
use crate::mac::read;

pub type Files = BTreeMap<&'static str, Vec<u8>>;
const NAME: &str = "file-time-machine";
#[cfg(target_os="macos")]
pub const RESOURCES: [&str; 5] = ["plugin.json","mcp_config.json","hooks.json","assets/icon.png","skills/task-history/SKILL.md"];
pub const UNAVAILABLE: &str = "无法安全核对 Antigravity 插件目录。请检查链接、所有者与访问权限。";
pub const CHANGED: &str = "接入状态已变化，请刷新后重试。";
const MARKER: &str = ".file-time-machine";
pub(crate) const OWNER: &[u8] = b"local.file-time-machine.review\n";

#[cfg(windows)]
fn read(path: &Path) -> Result<Option<Vec<u8>>, &'static str> {
    crate::win_setup::read(path).map_err(|_| UNAVAILABLE)
}

fn private_dir(path: &Path) -> Result<(), &'static str> {
    #[cfg(unix)]
    let result = fs::DirBuilder::new().mode(0o700).create(path);
    #[cfg(windows)]
    let result = fs::create_dir(path);
    result.map_err(|_| UNAVAILABLE)
}

pub(crate) fn ag_command(exe: &Path, windows_version: Option<&Version>) -> Result<String, &'static str> {
    if let Some(version) = windows_version {
        return Ok(format!(r#"powershell.exe -NoLogo -NoProfile -NonInteractive -Command "& (Join-Path ([Environment]::GetEnvironmentVariable('LOCALAPPDATA')) 'FileTimeMachinePlugin\app\{}\文件时光机.exe') --hook --antigravity | Out-String""#,version));
    }
    let path = exe.to_str().ok_or(UNAVAILABLE)?.replace('\'', "'\\''");
    Ok(format!("'{path}' --hook --antigravity"))
}

pub struct Plugin {
    home: PathBuf,
    files: Files,
}

impl Plugin {
    pub fn new(home: PathBuf, exe: PathBuf, command: String, mut files: Files) -> Result<Self, &'static str> {
        files.insert(MARKER, OWNER.to_vec());
        let mut mcp: Value = serde_json::from_slice(&files["mcp_config.json"]).map_err(|_| UNAVAILABLE)?;
        mcp["mcpServers"]["history"]["command"] = json!(exe);
        files.insert("mcp_config.json", mcp.to_string().into_bytes());
        let mut hooks: Value = serde_json::from_slice(&files["hooks.json"]).map_err(|_| UNAVAILABLE)?;
        for event in ["SessionStart","PreInvocation","PostInvocation","Stop"] {
            hooks[NAME][event][0]["command"] = json!(command);
        }
        files.insert("hooks.json", hooks.to_string().into_bytes());
        Ok(Self {home, files})
    }

    fn location(&self, create: bool) -> Result<PathBuf, &'static str> {
        let mut path = self.home.clone();
        if !path.is_absolute() || !path.is_dir() { return Err(UNAVAILABLE); }
        #[cfg(unix)]
        let owner = {
            if path.canonicalize().map_err(|_| UNAVAILABLE)? != path { return Err(UNAVAILABLE); }
            path.metadata().map_err(|_| UNAVAILABLE)?.uid()
        };
        #[cfg(windows)]
        crate::win_setup::safe(&path).map_err(|_| UNAVAILABLE)?;
        for part in [".gemini","config","plugins",NAME] {
            path.push(part);
            match fs::symlink_metadata(&path) {
                Ok(m) if m.is_dir() => {
                    #[cfg(unix)]
                    if m.uid() != owner || m.mode() & 0o022 != 0 { return Err(UNAVAILABLE); }
                    #[cfg(windows)]
                    if std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0 { return Err(UNAVAILABLE); }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    if create && part != NAME { private_dir(&path)?; }
                }
                _ => return Err(UNAVAILABLE),
            }
        }
        Ok(path)
    }

    pub fn managed(&self) -> Result<bool, &'static str> {
        Ok(read(&self.location(false)?.join(MARKER))?.as_deref() == Some(OWNER))
    }

    pub fn inspect(&self) -> Result<Value, &'static str> {
        let files = &self.files;
        let target = self.location(false)?;
        let info: Value = serde_json::from_slice(&files["plugin.json"]).map_err(|_| UNAVAILABLE)?;
        let version = info["version"].as_str().ok_or(UNAVAILABLE)?;
        let current = Version::parse(version).map_err(|_| UNAVAILABLE)?;
        if !target.try_exists().map_err(|_| UNAVAILABLE)? {
            return Ok(json!({"action":"install","version":version}));
        }
        if !self.managed()? {
            return Err("发现同名插件，无法确认由本应用安装。请先在 Antigravity 中核对，未覆盖。");
        }
        let repair = || json!({"action":"repair","version":version,"message":"插件资源缺失、已变化或应用位置有变。修复前会保留旧副本。"});
        let installed = read(&target.join("plugin.json"))?.and_then(|v|serde_json::from_slice::<Value>(&v).ok());
        let installed_version = installed.as_ref().and_then(|i| Version::parse(i["version"].as_str()?).ok());
        if installed_version.as_ref().is_some_and(|v| v > &current) {
            return Err("插件版本较新，请使用新版文件时光机。已阻止降级。");
        }
        // Never present a disabled hook group as a repair or upgrade that would turn it on.
        let hooks = read(&target.join("hooks.json"))?.and_then(|v|serde_json::from_slice::<Value>(&v).ok());
        if hooks.is_some_and(|v|v[NAME]["enabled"] == false) {
            return Ok(json!({"action":"disabled","version":installed.as_ref().and_then(|i|i["version"].as_str()),
                "message":"钩子已停用。请在 Antigravity 中核对启用设置。"}));
        }
        if let Some(v) = installed_version {
            if v < current { return Ok(json!({"action":"upgrade","from":v.to_string(),"version":version})); }
        }
        for (name, expected) in files {
            let Some(actual) = read(&target.join(name))? else { return Ok(repair()) };
            if &actual == expected { continue; }
            if !name.ends_with(".json") || serde_json::from_slice::<Value>(&actual).ok()
                != serde_json::from_slice::<Value>(expected).ok() { return Ok(repair()); }
        }
        Ok(json!({"action":"ready","version":version}))
    }

    pub fn change(&self, confirmed: &Value, remove: bool) -> Result<(), String> {
        let action = confirmed["action"].as_str().ok_or(CHANGED)?;
        let valid = if remove {
            matches!(action,"ready"|"repair"|"upgrade"|"disabled")
        } else { matches!(action,"install"|"repair"|"upgrade") };
        if !valid || &self.inspect()? != confirmed { return Err(CHANGED.into()); }
        let target = self.location(true)?;
        #[cfg(windows)]
        let _guard = ftm_reader::win_install::lock_private_directory(target.parent().unwrap()).map_err(|_|UNAVAILABLE)?;
        let config = target.parent().unwrap().parent().unwrap();
        let stage = config.join(format!(".ftm-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
        private_dir(&stage)?;
        let new = stage.join("plugin");
        let backup = stage.join("previous");
        if !remove {
            private_dir(&new)?;
            for (name, bytes) in &self.files {
                let path = new.join(name);
                fs::create_dir_all(path.parent().unwrap()).map_err(|_| UNAVAILABLE)?;
                fs::write(path,bytes).map_err(|_| UNAVAILABLE)?;
            }
        }
        if self.location(false)? != target || &self.inspect()? != confirmed { return Err(CHANGED.into()); }
        if confirmed["action"] != "install" {
            fs::rename(&target, &backup).map_err(|_| UNAVAILABLE)?;
        }
        if remove { return Ok(()); }
        if fs::rename(&new,&target).is_err() {
            if backup.exists() { fs::rename(&backup,&target).map_err(|_| UNAVAILABLE)?; }
            return Err("接入失败，原插件已保留。".into());
        }
        if !self.inspect().is_ok_and(|v| v["action"] == "ready") {
            fs::rename(&target,&new).map_err(|_| UNAVAILABLE)?;
            if backup.exists() { fs::rename(&backup,&target).map_err(|_| UNAVAILABLE)?; }
            return Err("插件校验未通过，已撤回这次变更。".into());
        }
        let _ = fs::remove_dir(stage); // Only remove an empty staging area. Never delete an old installation.
        Ok(())
    }
}

pub fn confirmed<'a>(status: &'a Value, request: &Value) -> Result<(&'a Value, bool), &'static str> {
    let host = status["hosts"].as_array().and_then(|rows| rows.iter().find(|h| h["id"] == request["host"])).ok_or(CHANGED)?;
    let state = &host["state"];
    let action = state["action"].as_str().ok_or(CHANGED)?;
    let remove = request["operation"] == "disconnect";
    if state != &request["state"] { return Err(CHANGED); }
    if remove {
        if !matches!(action,"ready"|"repair"|"upgrade"|"disabled"|"connect") { return Err(CHANGED); }
    } else if request["operation"] == "connect" && host["id"] == "codex" && state["can_connect"] == true {
        return Ok((state, false));
    } else if request["operation"] != action || !matches!(action,"install"|"upgrade"|"repair"|"connect") {
        return Err(CHANGED);
    }
    Ok((state, remove))
}

pub fn connect(version: &str) -> Value {
    json!({"action":"connect","version":version,
        "message":"本机资源已就绪。请在 Codex 中确认安装。返回窗口会自动检查，也可以点「检查连接」。"})
}

pub fn codex_link(index: &Path) -> Result<String, &'static str> {
    let text = index.to_str().ok_or(CHANGED)?;
    let quoted: String = text.bytes().map(|c| if c.is_ascii_alphanumeric() || b"._-~".contains(&c) {
        char::from(c).to_string()
    } else { format!("%{c:02X}") }).collect();
    Ok(format!("codex://plugins/{NAME}?marketplacePath={quoted}"))
}
