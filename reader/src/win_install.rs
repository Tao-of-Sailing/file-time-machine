//! Local, current-user installation for the portable Windows preview.
use crate::fs_at::{self, Dir};
use crate::store::{decode, read_file, sha256, Error, Result};
use serde_json::{json, Value};
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::Command;
use uuid::Uuid;

const IDENTIFIER: &str = "file-time-machine";
const MARKET: &str = "file-time-machine-local";
const INVALID: Error = Error::Message("体验包不完整或校验失败，请重新解压原 ZIP。");
const FILES: &[&str] = &[".codex-plugin/plugin.json", ".mcp.json", "hooks/hooks.json", "launcher.html",
    "skills/task-history/SKILL.md", "native/ftm.exe", "native/ftm-hook.exe",
    "native/ftm-mcp.exe", "reviewer/ftm-review.exe", "reviewer/WebView2Loader.dll"];

fn ensure(parent: &Dir, name: &str) -> Result<Dir> {
    fs_at::mkdir_at(parent, name)?;
    let child = fs_at::dir_at(parent, name)?;
    fs_at::check_writable_storage(&child)?;
    Ok(child)
}

fn in_tree(root: &Dir, path: &str, make_dirs: bool) -> Result<(Dir, String)> {
    let (parent, leaf) = path.rsplit_once('/').unwrap_or(("", path));
    let mut current = fs_at::dir_at(root, ".")?;
    for component in parent.split('/').filter(|part| !part.is_empty()) {
        current = if make_dirs { ensure(&current, component)? } else { fs_at::dir_at(&current, component)? };
    }
    Ok((current, leaf.to_owned()))
}

fn load(root: &Dir, path: &str) -> Result<Vec<u8>> {
    let (directory, leaf) = in_tree(root, path, false)?;
    read_file(&directory, &leaf)
}

fn codex(exe: Option<PathBuf>) -> Result<Option<PathBuf>> {
    let installed = || std::env::var_os("PATH").into_iter().flat_map(|path| {
        std::env::split_paths(&path).collect::<Vec<_>>()
    }).map(|dir| dir.join("codex.exe"))
        .find(|path| path.is_absolute() && path.is_file());
    let Some(exe) = exe.or_else(installed) else { return Ok(None) };
    if !exe.is_absolute() || !exe.is_file()
        || !exe.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.eq_ignore_ascii_case("codex.exe")) {
        return Err(Error::Message("请选择已安装的 codex.exe 完整路径。"));
    }
    let status = Command::new(&exe).args(["plugin", "add", "--help"])
        .stdout(std::process::Stdio::null()).status()?;
    if !status.success() { return Err(Error::Message("当前 Codex CLI 不支持本地插件安装。")); }
    Ok(Some(exe))
}

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

pub fn run() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref().is_some_and(|arg| arg == "--help" || arg == "-h") {
        println!("ftm-install.exe [--codex 已安装的 codex.exe 完整路径]");
        return Ok(());
    }
    let use_cli = match first.as_deref() {
        None => None,
        Some(flag) if flag == "--codex" =>
            Some(args.next().map(PathBuf::from).ok_or(Error::Message("--codex 缺少路径"))?),
        _ => return Err(Error::Message("请通过 --help 查看安装参数。")),
    };
    if args.next().is_some() { return Err(Error::Message("安装参数无效")); }
    let cli = codex(use_cli)?;
    let exe = std::env::current_exe()?;
    let outer = fs_at::open_dir(exe.parent().ok_or(INVALID)?)?;
    let plugin = fs_at::dir_at(&outer, "plugin")?;
    let hashes: Value = decode(&read_file(&outer, "checksums.json")?)?;
    let mut data = std::collections::BTreeMap::new();
    for path in FILES {
        let bytes = load(&plugin, path)?;
        if hashes[*path] != sha256(&bytes) { return Err(INVALID); }
        data.insert(*path, bytes);
    }
    let market_data = read_file(&outer, "marketplace.json")?;
    if hashes["marketplace.json"] != sha256(&market_data) { return Err(INVALID); }
    let manifest: Value = decode(&data[".codex-plugin/plugin.json"])?;
    let version = manifest["version"].as_str().filter(|s| s.len()<=60 && s.contains('.')
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c,b'.'|b'-')) && !s.ends_with('.'))
        .ok_or(INVALID)?;
    if manifest["name"] != IDENTIFIER { return Err(INVALID); }

    let base = fs_at::records_root()?.with_file_name("FileTimeMachinePlugin");
    let parent = fs_at::open_dir(base.parent().ok_or(INVALID)?)?;
    let base_dir = ensure(&parent, "FileTimeMachinePlugin")?;
    let market = ensure(&base_dir, "marketplace")?;
    let market_path = base.join("marketplace");
    let plugins = ensure(&market, "plugins")?;
    let name = format!("{IDENTIFIER}-{version}");
    let target = market_path.join("plugins").join(&name);
    let mut config: Value = decode(&data[".mcp.json"])?;
    config["mcpServers"]["history"]["command"] = json!(target.join("native/ftm-mcp.exe"));
    config["mcpServers"]["history"]["args"] = json!([target]);
    data.insert(".mcp.json", config.to_string().into_bytes());

    fs_at::lock(&market,true,None)?;
    let registry = ensure(&ensure(&market,".agents")?, "plugins")?;
    let expected_market: Value = decode(&market_data)?;
    let mut index: Value = match read_file(&registry,"marketplace.json") {
        Ok(bytes) => decode(&bytes)?,
        Err(Error::Io(err)) if err.kind()==io::ErrorKind::NotFound => expected_market.clone(),
        Err(error) => return Err(error),
    };
    if index["name"] != MARKET { return Err(Error::Message("安装路径已用于另一插件市场")); }
    let entries = index["plugins"].as_array_mut().ok_or(INVALID)?;
    let mut entry = expected_market["plugins"][0].clone();
    entry["source"]["path"] = json!(format!("./plugins/{name}"));
    if let Some(existing) = entries.iter_mut().find(|row| row["name"]==IDENTIFIER) {
        *existing = entry;
    } else {
        entries.push(entry);
    }
    match fs_at::dir_at(&plugins,&name) {
        Ok(existing) => {
            for (path,bytes) in &data {
                if load(&existing,path)? != *bytes {
                    return Err(Error::Message("本机已有不同内容的同版本，原安装保留。"));
                }
            }
        }
        Err(Error::Io(err)) if err.kind()==io::ErrorKind::NotFound => {
            let temporary = format!(".preview-{}", Uuid::new_v4().simple());
            let stage = Stage(market_path.join("plugins").join(&temporary));
            fs::create_dir(&stage.0)?;
            let root = fs_at::dir_at(&plugins,&temporary)?;
            fs_at::check_writable_storage(&root)?;
            for (path, bytes) in &data {
                let (directory, leaf) = in_tree(&root,path,true)?;
                fs_at::create_at(&directory,&leaf)?.write_all(bytes)?;
            }
            drop(root);
            fs::rename(&stage.0,&target)?;
        }
        Err(error) => return Err(error),
    }
    crate::publish::replace_json(&registry,"marketplace.json",&index)?;
    fs_at::unlock(&market)?;
    if let Some(cli) = cli {
        if !Command::new(&cli).args(["plugin","marketplace","add"]).arg(&market_path).status()?.success()
            || !Command::new(&cli).args(["plugin","add",&format!("{IDENTIFIER}@{MARKET}")]).status()?.success() {
            return Err(Error::Message("Codex CLI 未完成注册，请核对终端中的错误。"));
        }
        println!("文件时光机 {version} 安装完成。请在 Windows Codex 的本机工程会话右侧打开。");
    } else {
        let path = market_path.join(".agents/plugins/marketplace.json");
        let link = path.to_string_lossy().bytes().map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'~') {
                char::from(byte).to_string()
            } else { format!("%{byte:02X}") }
        }).collect::<String>();
        println!("已准备本机插件市场。在 Codex 桌面打开以下链接并选择安装。");
        println!("codex://plugins/{IDENTIFIER}?marketplacePath={link}");
    }
    Ok(())
}

// Shared by the desktop setup. Pin ancestors and reject reparse points before writing.
pub fn lock_private_directory(path: &std::path::Path) -> Result<impl Sized> {
    let dir = fs_at::open_dir(path)?;
    fs_at::check_writable_storage(&dir)?;
    fs_at::lock(&dir, true, None)?;
    Ok(dir)
}
