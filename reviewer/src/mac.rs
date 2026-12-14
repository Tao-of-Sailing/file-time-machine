// Background entry points return before Tauri starts. Only Finder offers installation.
use semver::Version;
use serde_json::{json, Value};
use std::{env, fs, io, path::{Path, PathBuf}, process::Command};
mod connections;
mod cleanup;
pub use cleanup::{profile,application,check_application,remove_application,unregister};
pub use connections::{install, status};

const NAME: &str = "file-time-machine";
const MARKET: &str = "file-time-machine-local";
const PLUGIN: &str = "file-time-machine@file-time-machine-local";
const MANIFEST: &str = ".codex-plugin/plugin.json";
const BINARY: &str = "Applications/文件时光机.app/Contents/MacOS/ftm-review";
const UNKNOWN: &str = "暂时无法核对安装，请检查文件访问权限。未修改插件配置。";

fn resources() -> io::Result<PathBuf> {
    let exe = env::current_exe()?;
    let contents = exe.parent().and_then(|p| p.parent())
        .ok_or_else(|| io::Error::other("找不到应用目录"))?;
    Ok(contents.join("Resources"))
}

pub(super) fn read(path: &Path) -> Result<Option<Vec<u8>>, &'static str> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Ok(m) if m.is_file() && path.canonicalize().is_ok_and(|p| p == path) =>
            fs::read(path).map(Some).map_err(|_| UNKNOWN),
        _ => Err(UNKNOWN),
    }
}

fn manifest(path: &Path) -> Result<Value, &'static str> {
    let bytes = read(path)?.ok_or("应用资源不完整，请重新解压安装包。")?;
    serde_json::from_slice(&bytes).map_err(|_| "安装清单损坏，请核对原始安装包。")
}

// Only the two application locations supported by the signed installer are valid.
fn locations(home: &Path) -> [(PathBuf, String); 2] {
    [(home.join(BINARY), format!("\"$HOME/{BINARY}\" --hook")),
     (Path::new("/").join(BINARY), format!("\"/{BINARY}\" --hook"))]
}

const FILES: [&str; 5] = [MANIFEST, ".mcp.json", "hooks/hooks.json", "launcher.html", "skills/task-history/SKILL.md"];
const CONFLICT: &str = "同版本的插件内容与应用不符。已保留原文件，请先核对来源。";

#[derive(PartialEq)]
enum Location { Current, Other, Incomplete }

// Recognize unchanged resources from published releases only when checking
// for a relocation. These versioned sources are never replaced.
fn previous_resource(version: &str, file: &str, actual: &[u8]) -> bool {
    let digest = match (version, file) {
        ("2.1.0-preview.3", "launcher.html") => "e86d4abc6c1b8a47e1ef8fbef5fbc1fa882f403a5394c712579f83fcfb58651a",
        ("2.1.0-preview.4", "launcher.html") => "d72dc14cbf05ef47ed6a1e46fac36ae9522cb8deee412057eadd6b484ba1c75e",
        ("2.2.0-preview.1", "launcher.html") => "a81939fda45e981698f5f5379878ae6aa204e26f102d8cc13908ee719c58598d",
        ("2.2.0-preview.2", "launcher.html") => "73e1d95c45f25de873bca01dd386cd412acd5be3eb543cd9cb926eed45200825",
        ("2.2.0-preview.3", "launcher.html") => "6f4d4055bd067bd3557dcd39beca782d40e5431534ca712e59d1ef8c26d95c31",
        // Local preview and public distribution used different author credits.
        ("2.2.0-preview.4", MANIFEST) => return matches!(ftm_reader::sha256(actual).as_str(),
            "ec7efaec3d4ba285fc2d82306590f98cc47a8e60ee2a79bb57868d40fd4d5308" |
            "4b109c6ac14ffcc3764cb44bf2f10ed50bcfd1743ad1a5d5c3811d9627057404"),
        ("2.2.0-preview.4", "launcher.html") => return matches!(ftm_reader::sha256(actual).as_str(),
            "fcea941358480e33ce39c8c768498535215774a9798f7e1e2ffba030d944e658" |
            "14b72a3814eddd2b01eedd5da37ee4a24139e37ff9f5818ae8ab95c9e4332efd"),
        ("2.1.0-preview.3" | "2.1.0-preview.4", "skills/task-history/SKILL.md") =>
            "ad91023f186edda39b5545ba681ffc04b143ebf8f86d4129f7a8f02e864629b3",
        _ => return false,
    };
    ftm_reader::sha256(actual) == digest
}

fn matches_plugin(template: &Path, installed: &Path, exe: &Path, hook: &str, version: &str) -> Result<Option<bool>, &'static str> {
    let mut complete = true;
    let current = manifest(&template.join(MANIFEST))?;
    for file in FILES {
        let Some(actual) = read(&installed.join(file))? else { complete=false; continue };
        if actual.is_empty() || (file.ends_with(".json") && actual==b"{}") { complete=false; continue; }
        if matches!(file, ".mcp.json" | "hooks/hooks.json" | MANIFEST) {
            let mut expected = manifest(&template.join(file))?;
            if file == MANIFEST {
                expected["version"] = json!(version);
            } else if file == ".mcp.json" {
                expected["mcpServers"]["history"]["command"] = json!(exe);
            } else {
                for event in ["UserPromptSubmit", "Stop", "Interrupt"] {
                    expected["hooks"][event][0]["hooks"][0]["command"] = json!(hook);
                }
            }
            if serde_json::from_slice::<Value>(&actual).ok() != Some(expected)
                && !(current["version"] != version && file == MANIFEST && previous_resource(version, file, &actual))
            { return Ok(None); }
        } else {
            let expected = fs::read_to_string(template.join(file)).map_err(|_| UNKNOWN)?;
            let expected = expected.replace(current["version"].as_str().ok_or(UNKNOWN)?, version);
            if expected.as_bytes() != actual
                && !(current["version"] != version && previous_resource(version, file, &actual))
            { return Ok(None); }
        }
    }
    Ok(Some(complete))
}

fn inspect_location(home: &Path, exe: &Path, template: &Path, installed: &Path, version: &str) -> Result<Option<Location>, &'static str> {
    match fs::symlink_metadata(installed) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_dir() => (),
        _ => return Err(UNKNOWN),
    }
    // Only missing/empty files in the known layout are repairable. Never
    // move third-party content, unknown commands, or links into a backup.
    let mut dirs = vec![installed.to_owned()];
    while let Some(dir) = dirs.pop() {
        if dir.canonicalize().map_err(|_| UNKNOWN)? != dir { return Err(UNKNOWN); }
        for entry in fs::read_dir(&dir).map_err(|_| UNKNOWN)? {
            let entry = entry.map_err(|_| UNKNOWN)?;
            let path = entry.path();
            let rel = path.strip_prefix(installed).map_err(|_| UNKNOWN)?;
            let kind = entry.file_type().map_err(|_| UNKNOWN)?;
            if kind.is_dir() && FILES.iter().any(|f| Path::new(f).starts_with(rel) && Path::new(f)!=rel) {
                dirs.push(path);
            } else if !kind.is_file() || !FILES.iter().any(|f| Path::new(f)==rel) {
                return Err(CONFLICT);
            }
        }
    }
    for (path, hook) in locations(home) {
        if let Some(complete) = matches_plugin(template, installed, &path, &hook, version)? {
            return Ok(Some(if !complete { Location::Incomplete }
                else if path == exe { Location::Current } else { Location::Other }));
        }
    }
    Err(CONFLICT)
}

pub fn verify_plugin(home: &Path, installed: &Path, version: &str) -> Result<(), &'static str> {
    let template = resources().map_err(|_| UNKNOWN)?.join("plugin");
    let exe = env::current_exe().map_err(|_| UNKNOWN)?;
    inspect_location(home, &exe, &template, installed, version)?.ok_or(CONFLICT)?;
    Ok(())
}

fn inspect() -> Result<Value, &'static str> {
    let home = PathBuf::from(env::var_os("HOME").ok_or(UNKNOWN)?);
    let codex = env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(||home.join(".codex"));
    if !codex.is_absolute() || (codex != home.join(".codex") && !codex.is_dir()) {
        return Err("找不到指定的 Codex 配置目录。请核对 CODEX_HOME，再检查连接。");
    }
    let exe = env::current_exe().map_err(|_| UNKNOWN)?;
    if !locations(&home).iter().any(|(path, _)| path == &exe) {
        return Err("请先将「文件时光机.app」移至个人或系统的「应用程序」文件夹，保留原名，再双击打开。");
    }
    let template = resources().map_err(|_| UNKNOWN)?.join("plugin");
    let info = manifest(&template.join(MANIFEST))?;
    let version = info["version"].as_str().ok_or(UNKNOWN)?;
    let current = Version::parse(version).map_err(|_| UNKNOWN)?;
    let market = home.join("Library/Application Support/FileTimeMachinePlugin/marketplace");
    let index = market.join(".agents/plugins/marketplace.json");
    let config = read(&codex.join("config.toml"))?.unwrap_or_default();
    let config = std::str::from_utf8(&config).ok().and_then(|s| s.parse::<toml::Table>().ok())
        .ok_or("无法解析 Codex 配置，请先检查 config.toml。")?;
    let plugin = config.get("plugins").and_then(|p| p.get(PLUGIN));
    let registration = config.get("marketplaces").and_then(|m| m.get(MARKET));
    if registration.is_some_and(|m| m.get("source").and_then(|v| v.as_str()) != market.to_str()
        || m.get("source_type").and_then(|v| v.as_str()) != Some("local")) {
        return Err("同名插件市场指向其他位置。为保护原配置，请先在 Codex 中核对来源。");
    }
    let enabled = plugin.and_then(|p| p.get("enabled")).and_then(|v| v.as_bool());
    let cache = codex.join("plugins/cache").join(MARKET).join(NAME);
    let repair = |reason: &str| json!({"action":"repair","version":version,"message":reason});
    let mut old = None;
    if let Some(bytes) = read(&index)? {
        let data: Value = serde_json::from_slice(&bytes).map_err(|_| "插件市场清单无法解析，已保留原文件。")?;
        let entries = data["plugins"].as_array().filter(|_| data["name"] == MARKET).ok_or(UNKNOWN)?;
        let mut ours = entries.iter().filter(|e| e["name"] == NAME);
        if let Some(entry) = ours.next() {
            if ours.next().is_some() || entry["source"]["source"] != "local" { return Err(UNKNOWN); }
            let source = entry["source"]["path"].as_str().ok_or(UNKNOWN)?;
            let v = source.strip_prefix("./plugins/file-time-machine-").ok_or("同名插件来源不符。请先在 Codex 中核对，未覆盖。")?;
            old = Some(Version::parse(v).map_err(|_| UNKNOWN)?);
        }
    }
    if cache.try_exists().map_err(|_|UNKNOWN)? {
        if cache.canonicalize().map_err(|_|UNKNOWN)? != cache { return Err(UNKNOWN); }
        for item in fs::read_dir(&cache).map_err(|_|UNKNOWN)? {
            let item = item.map_err(|_| UNKNOWN)?;
            if let Ok(v) = Version::parse(&item.file_name().to_string_lossy()) {
                if v > current { return Err("本机已有更高版本，请打开新版应用。已阻止降级。"); }
            }
        }
    }
    if old.as_ref().is_some_and(|v| v > &current) { return Err("本机已注册更高版本，请打开新版应用。已阻止降级。"); }
    if enabled == Some(false) {
        return Ok(json!({"action":"disabled","version":old.map(|v|v.to_string()),
            "message":"插件已停用。需要自动记录时，请在 Codex 中启用文件时光机。"}));
    }
    let target = market.join(format!("plugins/{NAME}-{version}"));
    let source = inspect_location(&home, &exe, &template, &target, version)?;
    let cached = inspect_location(&home, &exe, &template, &cache.join(version), version)?;
    let moved = || {
        let mut state = repair("安装源指向另一处应用。确认后会备份原配置，改用当前应用启动 MCP 和三项钩子，再打开 Codex。");
        state["relocate"] = json!(true);
        state
    };
    if source == Some(Location::Other) || cached == Some(Location::Other) { return Ok(moved()); }
    if source == Some(Location::Incomplete) || cached == Some(Location::Incomplete) {
        return Ok(repair("安装源或缓存缺少插件文件。确认后会备份原目录，并重新准备安装源。"));
    }
    if let Some(v) = old.as_ref().filter(|v| *v < &current) {
        if matches!(v.to_string().as_str(), "2.1.0-preview.3" | "2.1.0-preview.4" | "2.2.0-preview.1" | "2.2.0-preview.2" | "2.2.0-preview.3" | "2.2.0-preview.4") {
            let previous = market.join(format!("plugins/{NAME}-{v}"));
            if inspect_location(&home, &exe, &template, &previous, &v.to_string())? == Some(Location::Other) {
                let mut state = moved();
                state["from"] = json!(v.to_string());
                return Ok(state);
            }
        }
        return Ok(json!({"action":"upgrade","from":v.to_string(),"version":version,
            "message":"将准备新版安装源，并打开 Codex 供你确认。保留历史、项目开关和聊天暂停状态。"}));
    }
    if old.is_none() || source.is_none() {
        if plugin.is_none() && cached.is_none() {
            return Ok(json!({"action":"install","version":version,
                "message":"将准备本机安装源，并打开 Codex 供你确认。已有历史会保留。"}));
        }
        return Ok(repair("Codex 缺少本机插件安装源。修复会先备份现有配置。"));
    }
    if enabled != Some(true) || cached.is_none() {
        return Ok(crate::connections::connect(version));
    }
    // Only report a missing review record. Codex alone decides whether a hash is trusted.
    let reviews = config.get("hooks").and_then(|h| h.get("state"));
    let missing_review = ["user_prompt_submit", "stop", "interrupt"].iter().any(|event| {
        let key = format!("{PLUGIN}:hooks/hooks.json:{event}:0:0");
        reviews.and_then(|r| r.get(&key)).and_then(|r| r.get("trusted_hash")).is_none()
    });
    Ok(json!({"action":"ready","version":version,"check_hooks":missing_review}))
}

fn codex_status() -> Value {
    inspect().unwrap_or_else(|message| json!({"action":"notice","message":message}))
}

fn script(action: &str) -> Result<(), String> {
    let dir = resources().map_err(|e|e.to_string())?;
    let result = Command::new("/bin/zsh").args(["-f", "-c"])
        .arg(include_str!("../../integrations/mac_preview/install.zsh"))
        .args(["ftm-install", action]).current_dir(&dir).output().map_err(|e|e.to_string())?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr).trim().to_string());
    }
    Ok(())
}

fn install_codex(confirmed: &Value) -> Result<Value, String> {
    let state = codex_status();
    if &state != confirmed { return Err("安装状态已经变化，请刷新后重试。".into()); }
    let action = state["action"].as_str().unwrap_or_default();
    if !matches!(action, "install" | "upgrade" | "repair" | "ready") {
        return Err(state["message"].as_str().unwrap_or(UNKNOWN).into());
    }
    if action == "ready" { return Ok(state); }
    script(action)?;
    let after = codex_status();
    if after["action"] != "ready" && after["action"] != "connect" {
        return Err(after["message"].as_str().unwrap_or(UNKNOWN).into());
    }
    Ok(after)
}

pub fn dispatch() -> Option<i32> {
    let mut args = env::args_os().skip(1);
    let mode = args.next();
    let result = match mode.as_ref().and_then(|v| v.to_str()) {
        Some("--cli") => {
            let exit = ftm_reader::cli::run(env::args().skip(2).collect());
            return Some(if exit == std::process::ExitCode::SUCCESS { 0 } else { 1 });
        }
        Some("--hook") => {
            ftm_reader::hook::run(env::args().skip(2));
            return Some(0);
        }
        Some("--mcp") if args.next().is_none() => resources().and_then(ftm_reader::mcp::serve_app).map(|_| 0),
        Some("--antigravity-mcp") if args.next().is_none() => resources().and_then(ftm_reader::mcp::serve_antigravity).map(|_| 0),
        Some("--connections") if args.next().is_none() => { println!("{}",status()); return Some(0); }
        Some("--install-status") if args.next().is_none() => { println!("{}",codex_status()); return Some(0); }
        Some("--install") if args.next().is_none() => {
            let state = codex_status();
            if state["action"] == "repair" {
                eprintln!("请双击应用核对异常，确认后再修复安装。");
                return Some(1);
            }
            if state["action"] == "connect" {
                println!("请双击应用，打开 Codex 确认安装。");
                return Some(0);
            }
            install_codex(&state).map(|next| {
                if next["action"] == "ready" { println!("安装完成，请在 Codex 设置中核对三项 Hooks。"); }
                else { println!("请双击文件时光机，打开 Codex 确认安装。"); }
                0
            }).map_err(io::Error::other)
        }
        _ => return None,
    };
    Some(result.unwrap_or_else(|e| { eprintln!("文件时光机打开失败：{e}"); 1 }))
}
