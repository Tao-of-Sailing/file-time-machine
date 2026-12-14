use crate::{commands, recording, Error};
use crate::fs_at::{disconnected, Client};
use crate::store::Result;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, Read, Write};
#[cfg(unix)]
use std::os::fd::AsRawFd;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
#[cfg(windows)]
use std::os::windows::io::AsRawHandle;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{sync_channel, RecvTimeoutError};
use std::time::{Duration, Instant};
use uuid::Uuid;

const FILE: &str = "ui://file-time-machine/launcher.html";
const MIME: &str = "text/html;profile=mcp-app";
const INVALID: Error = Error::Message("入口参数无效");
const UNKNOWN: Error = Error::Message("未知操作");
const LAUNCH_FAILED: Error = Error::Message(if cfg!(target_os = "macos") {
    "ftm-review 未能启动或提前退出。请检查 macOS「系统设置 → 隐私与安全性」中的拦截提示。"
} else {
    "ftm-review 未能启动或提前退出。请检查系统提示和插件安装是否完整。"
});

struct Tool {
    name: &'static str,
    description: &'static str,
    fields: &'static [(&'static str, &'static str, bool)],
}

const TOOLS: &[Tool] = &[
    Tool { name: "begin", description: "在改文件前取得前序检查点。首次须指定文件或明确授权整个可见工程。",
        fields: &[("project", "string", true), ("files", "array", false), ("visible_project", "boolean", false)] },
    Tool { name: "finish", description: "结束一轮实际任务，保存检查点、名称及说明。previous 取 begin 返回的 checkpoint。",
        fields: &[("project", "string", true), ("previous", "string", true), ("name", "string", true), ("note", "string", true)] },
    Tool { name: "review", description: "重开历史。选 round_id 查看改动，选相对 path 查看正文差异，open_window 打开本机 App。",
        fields: &[("project", "string", true), ("round_id", "string", false), ("path", "string", false), ("open_window", "boolean", false)] },
    Tool { name: "launcher", description: "打开本地审阅入口", fields: &[] },
    Tool { name: "set_ui_language", description: "切换本机界面语言", fields: &[("language","string",true)] },
    Tool { name: "current_rounds", description: "显示当前聊天工程的工作轮次", fields: &[("refresh","boolean",false)] },
    Tool { name: "browse_history", description: "在本机只读浏览已有历史，不绑定聊天", fields: &[] },
    Tool { name: "open_round", description: "在独立窗口查看当前工程的一轮差异",
        fields: &[("round_id", "string", true), ("path", "string", false)] },
    Tool { name: "open_chat", description: "返回该轮所属的 Codex 聊天", fields: &[("round_id", "string", true)] },
    Tool { name: "rename_round", description: "在本机更改轮次标题。清空后恢复自动标题。",
        fields: &[("round_id", "string", true), ("name", "string", true), ("previous", "string", true), ("context", "string", true)] },
    Tool { name: "recording", description: "只在用户明确要求时为当前聊天工程开启或关闭自动记录，暂停或恢复当前聊天，或查询状态。开启时记录安全范围内的起始状态。无需传路径。",
        fields: &[("action", "string", true), ("context", "string", false)] },
];

impl Tool {
    fn available(&self, antigravity: bool) -> bool {
        !antigravity || !matches!(self.name, "begin" | "finish" | "review")
    }

    fn definition(&self, antigravity: bool) -> Value {
        let mut properties = serde_json::Map::new();
        let mut required = Vec::new();
        for &(key, kind, mandatory) in self.fields {
            let mut field = json!({"type": kind});
            match (key, kind) {
                ("project", _) => field["description"] = json!("用户选定工程的绝对规范路径"),
                ("context", _) => field["description"] = json!("仅供面板核对工程和聊天，其他调用请省略"),
                ("language", _) => field["enum"] = json!(["zh-CN","en"]),
                ("action", _) => field["enum"] = json!(["enable","pause","resume","status","disable"]),
                (_, "array") => field["items"] = json!({"type":"string"}),
                _ => {}
            }
            properties.insert(key.to_owned(), field);
            if mandatory { required.push(key); }
        }
        let mut value = json!({"name": self.name, "description": self.description,
            "inputSchema": {"type":"object", "properties":properties, "required":required, "additionalProperties":false}});
        match self.name {
            "launcher" => {
                value["title"] = json!("文件时光机");
                value["annotations"] = json!({"readOnlyHint":true});
                value["inputSchema"].as_object_mut().unwrap().remove("required");
                value["_meta"] = json!({"ui":{"resourceUri":FILE,"visibility":["app"]}});
                if antigravity {
                    value["_meta"]["com.google.antigravity/ui"] = json!({
                        "entrypoints":[{"type":"aux_pane","title":"文件时光机"}]});
                } else {
                    value["_meta"]["openai/ui"] = json!({"entrypoints":[{"type":"thread"}]});
                }
            }
            "set_ui_language" | "current_rounds" | "browse_history" | "open_round" | "open_chat" | "rename_round" | "recording" => {
                value["annotations"] = json!({"readOnlyHint": self.name=="current_rounds"});
                value["_meta"] = json!({"ui":{"visibility":if self.name=="recording" { vec!["model","app"] } else { vec!["app"] }}});
            }
            _ => {}
        }
        value
    }

    fn verify(&self, args: &Value) -> Result<()> {
        let args = args.as_object().ok_or(INVALID)?;
        if self.fields.iter().any(|&(key, _, required)| required && !args.contains_key(key)) {
            return Err(INVALID);
        }
        for (key, value) in args {
            let &(_, kind, _) = self.fields.iter().find(|&&(name, _, _)| name == key).ok_or(INVALID)?;
            let valid = match kind {
                "string" => value.is_string(),
                "boolean" => value.is_boolean(),
                "array" => value.as_array().is_some_and(|items| items.iter().all(Value::is_string)),
                _ => false,
            };
            if !valid { return Err(INVALID); }
        }
        Ok(())
    }
}

struct Server {
    root: PathBuf,
    bundled: bool,
    antigravity: bool,
    project: PathBuf,
    pinned: Option<(u64,u64)>,
    roots: Roots,
    // A path may be revisited after other chats. Only use these pins to
    // reject substitutions, never to choose a project.
    seen: HashMap<PathBuf, (u64,u64)>,
    sessions: crate::storage::Sessions,
    page: Option<String>,
    version: Value,
    client: Client,
}

// Only Codex uses a project process. Antigravity shares its MCP process
// across conversations, so its roots cannot identify the selected one.
enum Roots {
    Unadvertised,
    Pending(String, Instant),
    Missing,
    Single(PathBuf, (u64,u64)),
    Ambiguous,
}

fn directory_id(path: &Path) -> Option<(u64,u64)> {
    use crate::fs_at::*;
    if !path.is_absolute() || !same_location(path, &path.canonicalize().ok()?) {return None}
    identity(&open_dir(path).ok()?).ok()
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

// The Codex resource process in CODEX_HOME is shared. Neither that cwd
// nor a list of global workspaces is the selection in the composer.
fn config_dir(path: &Path) -> bool {
    std::env::var_os("CODEX_HOME").map(PathBuf::from)
        .or_else(|| home().map(|p| p.join(".codex")))
        .is_some_and(|d| path == d || d.canonicalize().is_ok_and(|v| v==path))
}

fn local_root(reply: &Value) -> Option<Roots> {
    if reply.get("error").is_some() { return None; }
    let roots = reply["result"]["roots"].as_array()?;
    if roots.is_empty() { return Some(Roots::Missing); }
    let [root] = roots.as_slice() else {return None};
    let uri = root["uri"].as_str()?.strip_prefix("file://")?;
    if !uri.starts_with('/') || uri.contains(['?', '#']) { return None; }
    let decoded = percent_encoding::percent_decode_str(uri).decode_utf8().ok()?;
    if decoded.contains(['\0','\\']) || decoded.starts_with("//") || decoded.split('/').any(|s| matches!(s,"."|"..")) {return None}
    #[cfg(windows)]
    let decoded = decoded.strip_prefix('/')?;
    let path = crate::fs_at::hook_source(Path::new(&*decoded)).ok()?.into_owned();
    Some(Roots::Single(path.clone(),directory_id(&path)?))
}

impl Server {
    fn reply(&mut self, request: &Value) -> Result<Value> {
        let meta = json!({"ui":{"permissions":{"clipboardWrite":{}}}});
        let params = &request["params"];
        match request["method"].as_str().ok_or(UNKNOWN)? {
            "initialize" => Ok(json!({"protocolVersion":"2024-11-05", "capabilities":{"tools":{},"resources":{}},
                "serverInfo":{"name":"file-time-machine", "version":self.version}})),
            "ping" => Ok(json!({})),
            "resources/list" => Ok(json!({"resources":[{"uri":FILE,"name":"文件时光机","mimeType":MIME,"_meta":meta}]})),
            "resources/templates/list" => Ok(json!({"resourceTemplates":[]})),
            "resources/read" if params["uri"] == FILE => Ok(json!({"contents":[{"uri":FILE,"mimeType":MIME,"_meta":meta,
                "text": self.page.as_ref().ok_or(Error::Message("插件缺少入口页面，请重新安装文件时光机。"))?}]})),
            "tools/list" => Ok(json!({"tools":TOOLS.iter().filter(|t| t.available(self.antigravity))
                .map(|t| t.definition(self.antigravity)).collect::<Vec<_>>()})),
            "tools/call" => {
                let tool = TOOLS.iter().find(|tool| params["name"] == tool.name && tool.available(self.antigravity)).ok_or(UNKNOWN)?;
                let empty = json!({});
                let args = params.get("arguments").unwrap_or(&empty);
                let result = tool.verify(args).and_then(|()| self.call(tool.name, args, &params["_meta"]));
                if tool.name == "launcher" && result.is_ok() {
                    return Ok(if self.antigravity { json!({"content":[{"type":"text","text":"文件时光机已在右侧打开。"}]}) }
                        else { json!({"content":[]}) });
                }
                let mut result = result;
                if tool.name == "current_rounds" {
                    if let Ok(ref mut data) = result {
                        data["ui_language"] = json!(crate::storage::language::current());
                    }
                }
                Ok(match result {
                    Ok(data) => json!({"content":[{"type":"text","text":data.to_string()}]}),
                    Err(error) if tool.name == "current_rounds" && !matches!(error, Error::Disconnected) =>
                        json!({"isError":true,"_meta":{"ui_language":crate::storage::language::current()},
                            "content":[{"type":"text","text":error.message()}]}),
                    Err(Error::Disconnected) => return Err(Error::Disconnected),
                    Err(error) => json!({"isError":true,"content":[{"type":"text","text":error.message()}]}),
                })
            }
            _ => Err(UNKNOWN),
        }
    }

    fn call(&mut self, operation: &str, args: &Value, meta: &Value) -> Result<Value> {
        let session = meta["threadId"].as_str();
        let selection = || (args["round_id"].as_str(), args["path"].as_str());
        match operation {
            "launcher" => return Ok(Value::Null),
            "set_ui_language" => {
                let value = args["language"].as_str().ok_or(INVALID)?;
                crate::storage::language::set(value)?;
                return Ok(json!({"ui_language":value}));
            }
            "browse_history" => {
                let mut command = Command::new(self.reviewer()?);
                command.arg("--browse");
                self.launch(command)?;
                return Ok(json!({"opened":true,"window_ready":true}));
            }
            "begin" | "finish" => return recording::manual(operation, args, path(args)?, session, self.client),
            "review" => {
                let (round, file) = selection();
                let open = args["open_window"] == true;
                let project = path(args)?;
                let (history, (mut data, selected)) = recording::with_history(project, self.client, |store| {
                    Ok((store.path.clone(), commands::review(store, round, file, round.is_some() || file.is_some() || open)?))
                })?;
                if open {
                    data["window_pid"] = json!(self.open(&history, selected.as_deref().ok_or(INVALID)?, file)?);
                    data["window_ready"] = json!(true);
                }
                return Ok(data);
            }
            _ => {}
        }
        #[cfg(any(target_os = "macos", windows))]
        if self.antigravity {
            return match crate::desktop::resolve(meta)? {
                Some((path, session)) if operation == "recording" => {
                    // This is the only model-visible operation. File names and
                    // private session identifiers are only needed in the panel.
                    let mut result = self.bound(&path, &session, operation, args)?;
                    if let Some(fields) = result.as_object_mut() {
                        fields.retain(|k,_| matches!(k.as_str(), "project"|"enabled"|"paused"|"awaiting_end"|"warning"));
                    }
                    Ok(result)
                }
                Some((path, session)) => self.bound(&path, &session, operation, args),
                None => self.recall(meta["antigravity.google/conversation_id"].as_str(), operation, args),
            }
        }
        let home = home();
        let session = session.filter(|s| !s.trim().is_empty());
        let waiting = |message: &str| {
            if operation == "current_rounds" { Ok(json!({"waiting_for_project":true, "message":message})) }
            else { Err(Error::Message("请在带有本机工程的聊天中打开文件时光机。")) }
        };
        let usable = |p: &Path| p.parent().is_some()
            && !p.starts_with(&self.root)
            && !config_dir(p)
            && !p.ancestors().any(|a| a.extension().is_some_and(|v| v == "app"))
            && !home.as_ref().is_some_and(|h| h==p || h.canonicalize().is_ok_and(|v| v==p));
        let local = usable(&self.project);
        let (project,pinned) = match &self.roots {
            Roots::Unadvertised if local => (&self.project, self.pinned),
            Roots::Unadvertised | Roots::Missing if !local => return self.recall(session, operation, args),
            Roots::Single(root,id) if usable(root) && (!local || Some(*id)==self.pinned) => (root, Some(*id)),
            Roots::Single(..) | Roots::Ambiguous => return waiting("Codex 的目录不唯一或与启动位置不符。请在目标目录重新打开对话。"),
            Roots::Pending(_,at) if operation=="current_rounds" && at.elapsed()<Duration::from_secs(10) =>
                return Ok(json!({"waiting_for_project":true,"checking_roots":true})),
            _ => return waiting("收到工程目录后会自动显示历史。"),
        };
        if pinned.is_none() || directory_id(project) != pinned {
            return Err(Error::Message("本机工程目录不可用，请确认目录仍存在且可以访问。"));
        }
        if let Some(session)=session {return self.bound(project,session,operation,args)}
        self.preview(project, operation, args, None)
    }

    fn recall(&mut self, id: Option<&str>, operation: &str, args: &Value) -> Result<Value> {
        if !matches!(operation, "current_rounds" | "open_round" | "open_chat") {
            return Err(Error::Message("尚未确认当前对话的工程，暂时只能查看历史。"));
        }
        if let Some(uuid) = id.filter(|s| s.len()==36).and_then(|s| Uuid::parse_str(s).ok()).filter(|u| !u.is_nil()) {
            let session = if self.antigravity { format!("antigravity:{uuid}") } else { uuid.to_string() };
            match self.sessions.find(&session, self.client) {
                Ok(Some(path)) => {
                    #[cfg(any(target_os="macos",windows))]
                    let identity = crate::desktop::project_identity(&path).ok();
                    #[cfg(not(any(target_os="macos",windows)))]
                    let identity = directory_id(&path);
                    if let Some(pin) = identity {
                        if *self.seen.entry(path.clone()).or_insert(pin) != pin {
                            return Err(Error::Message("本机工程目录已被替换。请核对当前目录。"));
                        }
                        let result = self.preview(&path, operation, args, Some(&session))?;
                        if directory_id(&path) == identity { return Ok(result); }
                    }
                }
                Err(Error::Disconnected) => return Err(Error::Disconnected),
                _ => {}
            }
        }
        if operation != "current_rounds" { return Err(Error::Message("无法确认工程，请刷新后重试。")); }
        Ok(json!({"waiting_for_project":true}))
    }

    fn preview(&self, project: &Path, operation: &str, args: &Value, historical: Option<&str>) -> Result<Value> {
        match operation {
            "current_rounds" => {
                let mut panel=recording::panel(project,"",true,self.client)?;
                if let Some(session) = historical {
                    if !panel["rounds"].as_array().is_some_and(|rows| rows.iter().any(|row|row["session_id"] == session)) {
                        return Err(Error::Message("聊天历史已变化，请刷新后重试。"));
                    }
                    panel["historical_session"]=json!(true);
                }
                if panel["rounds"].as_array().is_some_and(Vec::is_empty) && matches!(self.roots,Roots::Unadvertised) {
                    return Ok(json!({"waiting_for_project":true}));
                }
                panel["awaiting_session"]=json!(true);
                panel.as_object_mut().unwrap().remove("confirmed_round");
                Ok(panel)
            }
            "open_round" | "open_chat" => self.bound(project,"",operation,args),
            _ => Err(Error::Message("正在等待聊天标识，当前仅可查看历史。")),
        }
    }

    fn bound(&self, project: &Path, session: &str, operation: &str, args: &Value) -> Result<Value> {
        if let Some(context) = args["context"].as_str() {
            let path = crate::fs_at::hook_source(project)?;
            if context != format!("{}:{session}", recording::key(&path)) {
                return Err(Error::Message("工程或聊天已切换，请刷新后再操作。"));
            }
        }
        match operation {
            "current_rounds" => recording::panel(project, session, true, self.client),
            "rename_round" => recording::with_history(project,self.client,|store| crate::titles::rename(store,args)),
            "recording" if args["action"] == "status" => recording::panel(project, session, false, self.client),
            "recording" => recording::configure_from(&json!({
                "cwd":project, "session_id":session, "action":args["action"]
            }), Some(self.client)),
            "open_round" | "open_chat" => {
                let (round, file) = (args["round_id"].as_str(), args["path"].as_str());
                let round = round.filter(|id| !id.is_empty()).ok_or(INVALID)?;
                if operation == "open_round" {
                    let history = recording::with_history(project, self.client, |store| {
                        commands::review(store, Some(round), file, true)?;
                        Ok(store.path.clone())
                    })?;
                    self.open(&history, round, file)?;
                    return Ok(json!({"opened":true,"window_ready":true}));
                }
                let source = recording::with_history(project, self.client, |store| {
                    crate::book::validated_rounds(store)?.into_iter()
                        .find(|row| row["id"] == round).and_then(|row| Uuid::parse_str(row["session_id"].as_str()?).ok())
                        .ok_or(Error::Message("这轮没有已知的来源聊天"))
                })?;
                open_chat(source)?;
                Ok(json!({"opened":true}))
            }
            _ => Err(UNKNOWN),
        }
    }

    fn reviewer(&self) -> Result<PathBuf> {
        let exe = if self.bundled {
            // Never let MCP arguments or a writable plugin manifest choose the child.
            std::env::current_exe()?
        } else {
            self.separate_reviewer()?
        };
        if !exe.is_file() || exe.is_symlink() { return Err(Error::Message("独立审阅窗口不可用")); }
        Ok(exe)
    }

    fn open(&self, store: &Path, round: &str, file: Option<&str>) -> Result<u32> {
        let mut command = Command::new(self.reviewer()?);
        command.arg("--native").arg("--history").arg(store).arg("--round").arg(round);
        if let Some(file) = file { command.arg("--path").arg(file); }
        self.launch(command)
    }

    fn separate_reviewer(&self) -> Result<PathBuf> {
        let relative = if cfg!(target_os = "macos") {
            "reviewer/文件时光机.app/Contents/MacOS/ftm-review"
        } else if cfg!(windows) { "reviewer/ftm-review.exe" } else { "reviewer/ftm-review" };
        let mut exe = self.root.clone();
        for component in Path::new(relative) {
            exe.push(component);
            if exe.is_symlink() { return Err(Error::Message("独立审阅窗口不可用")); }
        }
        Ok(exe)
    }

    fn launch(&self, mut command: Command) -> Result<u32> {
        // Private one-shot response pipe. No MCP handles or history locks follow the reviewer.
        command.env("FTM_WINDOW_ACK", "1")
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(unix)]
        unsafe {
            command.pre_exec(|| if libc::setsid() < 0 { Err(io::Error::last_os_error()) } else { Ok(()) });
        }
        #[cfg(windows)]
        command.creation_flags(0x0000_0208); // detached, new process group
        // One-shot clients may have closed stdin after writing their single request.
        let monitor = !disconnected(self.client);
        let (send, receive) = sync_channel(1);
        std::thread::spawn(move || {
            let Ok(mut child) = command.spawn() else { return };
            let mut signal = [0u8; 6];
            let result = match child.stdout.take().unwrap().read_exact(&mut signal) {
                Ok(()) if signal == *b"FTM_OK" => Ok(child.id()),
                Ok(()) if signal == *b"FTM_NO" => Err(Error::Message("审阅窗口未能加载所选内容，请查看窗口提示。")),
                _ => Err(LAUNCH_FAILED),
            };
            let _ = send.send(result);
            let _ = child.wait();
        });
        let start = Instant::now();
        loop {
            match receive.recv_timeout(Duration::from_millis(50)) {
                Ok(result) => return result,
                Err(RecvTimeoutError::Disconnected) => return Err(LAUNCH_FAILED),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if monitor && disconnected(self.client) { return Err(Error::Disconnected); }
            if start.elapsed() >= Duration::from_secs(10) {
                return Err(Error::Message("10 秒内未收到窗口确认。请检查系统提示或审阅窗口是否仍在加载。"));
            }
        }
    }
}

fn open_chat(id: Uuid) -> Result<()> {
    open_link(&format!("codex://threads/{id}")).then_some(()).ok_or(Error::Message("无法打开来源聊天"))
}

// The webview can request one of two destinations, never supply a URL.
pub fn open_brand(target: &str) -> bool {
    match target {
        "author" => open_link("https://github.com/Tao-of-Sailing"),
        "github" => open_link("https://github.com/Tao-of-Sailing/file-time-machine"),
        _ => false,
    }
}

#[cfg(unix)]
fn open_link(url: &str) -> bool {
    Command::new("/usr/bin/open").arg(url).status().is_ok_and(|s| s.success())
}

#[cfg(windows)]
fn open_link(url: &str) -> bool {
    use std::ptr::null;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let url = url.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let result = unsafe { ShellExecuteW(std::ptr::null_mut(), null(), url.as_ptr(), null(), null(), 1) };
    result as usize > 32
}

fn path(args: &Value) -> Result<&Path> {
    args["project"].as_str().map(Path::new).ok_or(INVALID)
}

pub fn serve(root: PathBuf, project: PathBuf) -> io::Result<()> {
    serve_inner(root, project, false, false)
}

#[cfg(windows)]
pub fn serve_installed(plugin: PathBuf, page: String, version: String, antigravity: bool) -> io::Result<()> {
    let project = if antigravity { PathBuf::new() } else { std::env::current_dir()? };
    serve_page(plugin, project, true, antigravity, Some(page), Value::String(version))
}

#[cfg(target_os = "macos")]
pub fn serve_app(resources: PathBuf) -> io::Result<()> {
    serve_inner(resources.join("plugin"), std::env::current_dir()?, true, false)
}

#[cfg(target_os = "macos")]
pub fn serve_antigravity(resources: PathBuf) -> io::Result<()> {
    serve_inner(resources.join("plugin"), PathBuf::new(), true, true)
}

fn serve_inner(root: PathBuf, project: PathBuf, bundled: bool, antigravity: bool) -> io::Result<()> {
    let path = root.join(".codex-plugin/plugin.json");
    let manifest = std::fs::read(path).or_else(|_| std::fs::read(root.join("plugin.json")))?;
    let manifest: Value = serde_json::from_slice(&manifest)?;
    let page = std::fs::read_to_string(root.join("launcher.html")).ok();
    serve_page(root, project, bundled, antigravity, page, manifest["version"].clone())
}

fn serve_page(root: PathBuf, project: PathBuf, bundled: bool, antigravity: bool,
              page: Option<String>, version: Value) -> io::Result<()> {
    let input = io::stdin().lock();
    #[cfg(unix)]
    let client = input.as_raw_fd();
    #[cfg(windows)]
    let client = input.as_raw_handle();
    let pinned=directory_id(&project);
    let mut server = Server { page, root, project, pinned, roots:Roots::Unadvertised, seen:HashMap::new(),
        sessions:Default::default(), bundled, antigravity, version, client };
    let mut can_list=false;
    #[cfg(any(target_os = "macos", windows))]
    let mut connection = None;
    #[cfg(any(target_os = "macos", windows))]
    let mut initialized = false;
    let mut output = io::stdout().lock();
    for line in input.lines() {
        let Ok(req) = serde_json::from_str::<Value>(&line?) else { continue };
        let method = req["method"].as_str();
        let refresh = method == Some("tools/call") && req["params"]["name"] == "current_rounds"
            && req["params"]["arguments"] == json!({"refresh":true});
        match method {
            Some("initialize") => can_list=!antigravity && !config_dir(&server.project)
                && !server.project.starts_with(&server.root) && req["params"]["capabilities"]["roots"].is_object(),
            None => {
                if matches!(&server.roots,Roots::Pending(token,_) if req["id"]==token.as_str()) {
                    server.roots=local_root(&req).unwrap_or(Roots::Ambiguous);
                    if let Roots::Single(path,id) = &server.roots {
                        if server.seen.entry(path.clone()).or_insert(*id) != id {
                            server.roots=Roots::Ambiguous;
                        }
                    }
                }
                continue;
            }
            _ => {}
        }
        // A host may finish the tool call before answering roots/list. Never
        // block stdin on that answer, nor let an older response win a switch.
        if can_list && (refresh || matches!(method,Some("notifications/initialized"|"notifications/roots/list_changed"))) {
            let token=Uuid::new_v4().to_string();
            writeln!(output,"{}",json!({"jsonrpc":"2.0","method":"roots/list","id":token}))?;
            output.flush()?;
            server.roots=Roots::Pending(token, Instant::now());
        }
        #[cfg(any(target_os = "macos", windows))]
        if bundled {
            use crate::desktop::{connected, Host};
            if req["method"] == "initialize" && req.get("id").is_some() { initialized = true; }
            if initialized && connection.is_none() && req["method"] == "notifications/initialized" {
                connection = connected(if antigravity { Host::Antigravity } else { Host::Codex }).ok();
            }
        }
        let Some(id) = req.get("id") else { continue };
        let reply = match server.reply(&req) {
            Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
            Err(Error::Disconnected) => break,
            Err(error) => json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":error.message()}}),
        };
        writeln!(output, "{reply}")?;
        output.flush()?;
    }
    Ok(())
}
