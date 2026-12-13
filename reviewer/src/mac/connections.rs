// Finder connection management. No project is selected here.
use super::{codex_status, install_codex, read, resources, script, BINARY};
use crate::connections::{self, Files, Plugin, RESOURCES, UNAVAILABLE};
use ftm_reader::desktop::{evidence, Host};
use serde_json::{json, Value};
use std::{env, path::{Path, PathBuf}, process::Command};

fn detected(name: &str, id: &str) -> bool {
    [PathBuf::from("/Applications"), PathBuf::from(env::var_os("HOME").unwrap_or_default()).join("Applications")]
        .iter().any(|base| {
            let path = base.join(format!("{name}.app/Contents/Info.plist"));
            path.is_file() && Command::new("/usr/bin/plutil").args(["-extract","CFBundleIdentifier","raw"])
                .arg(path).output().is_ok_and(|v| v.status.success() && String::from_utf8_lossy(&v.stdout).trim() == id)
        })
}

fn template() -> Result<Plugin, &'static str> {
    let home = PathBuf::from(env::var_os("HOME").ok_or(UNAVAILABLE)?);
    let exe = env::current_exe().map_err(|_| UNAVAILABLE)?;
    if exe != home.join(BINARY) && exe != Path::new("/").join(BINARY) {
        return Err("请将「文件时光机.app」放入个人或系统的「应用程序」文件夹，再双击打开。");
    }
    let root = resources().map_err(|_| UNAVAILABLE)?.join("antigravity");
    let mut files = Files::new();
    for name in RESOURCES {
        files.insert(name, read(&root.join(name))?.ok_or("应用资源不完整，请重新解压。")?);
    }
    let command = connections::ag_command(&exe, None)?;
    Plugin::new(home, exe, command, files)
}

fn desktop_state() -> Value {
    template().and_then(|plugin| plugin.inspect()).unwrap_or_else(|message|json!({"action":"notice","message":message}))
}

pub fn status() -> Value {
    let codex = detected("ChatGPT","com.openai.codex") || detected("Codex","com.openai.codex");
    let ag = detected("Antigravity","com.google.antigravity");
    let application = env::current_exe().ok().and_then(|p| p.ancestors().nth(3).map(Path::to_owned));
    let other = env::var_os("HOME").and_then(|home| {
        super::locations(Path::new(&home)).into_iter().find_map(|(exe,_)| {
            let app = exe.ancestors().nth(3)?;
            (application.as_deref()!=Some(app) && exe.is_file()).then(||app.to_owned())
        })
    });
    json!({"application":application,"other_application":other,"hosts":[
        {"id":"codex","name":"Codex","detected":codex,"state":codex_status(),"evidence":evidence(Host::Codex)},
        {"id":"antigravity","name":"Antigravity Desktop","detected":ag,"state":desktop_state(),"evidence":evidence(Host::Antigravity)}
    ]})
}

pub fn install(confirmed: &Value) -> Result<Value, String> {
    let initial = status();
    let (state, remove) = connections::confirmed(&initial, confirmed)?;
    if confirmed["host"] == "antigravity" {
        script("verify")?;
        template()?.change(state, remove)?;
    } else if remove {
        script("disconnect")?;
        if !matches!(codex_status()["action"].as_str(),Some("install"|"connect")) {
            return Err("请在 Codex 中检查插件是否已移除。".into());
        }
    } else {
        if confirmed["operation"] != "connect" { install_codex(state)?; }
        script("verify")?;
        let after = codex_status();
        if after["action"] == "ready" { return Ok(status()); }
        if after["action"] != "connect" { return Err(connections::CHANGED.into()); }
        let home = PathBuf::from(env::var_os("HOME").ok_or(UNAVAILABLE)?);
        let index = home.join("Library/Application Support/FileTimeMachinePlugin/marketplace/.agents/plugins/marketplace.json");
        let url = connections::codex_link(&index)?;
        open_codex(&url)?;
    }
    Ok(status())
}

fn open_codex(url: &str) -> Result<(), String> {
    if Command::new("/usr/bin/open").args(["-b","com.openai.codex",url]).status().is_ok_and(|v|v.success()) {
        Ok(())
    } else {
        Err("无法打开 Codex。请确认桌面版已安装，然后重试。".into())
    }
}
