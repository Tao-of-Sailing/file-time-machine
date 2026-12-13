// The running bundle is the only application this window can remove.
use super::{env, locations, manifest, resources, script, Command, PathBuf, Version, MANIFEST, UNKNOWN};
use crate::cleanup::{inventory::Files, Profile, Result};

pub fn profile() -> Result<Profile> {
    let home = PathBuf::from(env::var_os("HOME").ok_or(UNKNOWN)?);
    let codex = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".codex"));
    let exe = env::current_exe().map_err(|_| UNKNOWN)?;
    let [(user, _), (system, _)] = locations(&home);
    let other = if exe == user {
        system
    } else if exe == system {
        user
    } else {
        return Err("请从「应用程序」中打开已安装的文件时光机，再管理卸载。".into());
    };
    let data = manifest(&resources().map_err(|_| UNKNOWN)?.join("plugin").join(MANIFEST))?;
    Ok(Profile {
        version: Version::parse(data["version"].as_str().ok_or(UNKNOWN)?).map_err(|_| UNKNOWN)?,
        app: exe.ancestors().nth(3).ok_or(UNKNOWN)?.to_path_buf(),
        other: Some(other.ancestors().nth(3).ok_or(UNKNOWN)?.to_path_buf()),
        base: home.join("Library/Application Support/FileTimeMachinePlugin"),
        home,
        codex,
        windows: false,
    })
}

pub fn application(p: &Profile) -> Result<Files> {
    let mut files = Files::default();
    files.tree(
        &p.app,
        &[
            "Contents/Info.plist",
            "Contents/MacOS/ftm-review",
            "Contents/_CodeSignature/CodeResources",
            "Contents/Resources/icon.icns",
            "Contents/Resources/marketplace.json",
            "Contents/Resources/校验清单.sha256",
            "Contents/Resources/第三方说明.zip",
            "Contents/Resources/antigravity/assets/icon.png",
            "Contents/Resources/antigravity/plugin.json",
            "Contents/Resources/antigravity/mcp_config.json",
            "Contents/Resources/antigravity/hooks.json",
            "Contents/Resources/antigravity/skills/task-history/SKILL.md",
            "Contents/Resources/plugin/.codex-plugin/plugin.json",
            "Contents/Resources/plugin/.mcp.json",
            "Contents/Resources/plugin/hooks/hooks.json",
            "Contents/Resources/plugin/launcher.html",
            "Contents/Resources/plugin/skills/task-history/SKILL.md",
        ],
    )?;
    Ok(files)
}

pub fn check_application(p: &Profile) -> Result<()> {
    script("verify")?;
    let id = Command::new("/usr/bin/plutil")
        .args(["-extract", "CFBundleIdentifier", "raw"])
        .arg(p.app.join("Contents/Info.plist"))
        .output()
        .map_err(|_| UNKNOWN)?;
    if !id.status.success()
        || String::from_utf8_lossy(&id.stdout).trim()
            != serde_json::from_str::<serde_json::Value>(include_str!("../../tauri.conf.json")).unwrap()
                ["identifier"]
                .as_str()
                .ok_or(UNKNOWN)?
    {
        return Err("无法确认当前应用身份。".into());
    }
    let own = std::process::id().to_string();
    let result = Command::new("/usr/sbin/lsof")
        .args(["-nP", "-t", "--"])
        .arg(p.app.join("Contents/MacOS/ftm-review"))
        .output()
        .map_err(|_| UNKNOWN)?;
    if !result.status.success()
        || String::from_utf8_lossy(&result.stdout)
            .lines()
            .any(|pid| pid != own)
    {
        return Err("应用正在使用中。请等任务完成，并关闭其他审阅窗口及客户端后重试。".into());
    }
    Ok(())
}
pub fn remove_application(p: &Profile, files: &Files) -> Result<()> {
    files.remove()?;
    if p.app.try_exists().unwrap_or(true) {
        return Err("应用仍在原位置。请核对访问权限。".into());
    }
    Ok(())
}

pub fn unregister(market: bool) -> Result<()> {
    script(if market { "unregister" } else { "disconnect" })
}
