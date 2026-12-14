#![cfg_attr(windows, windows_subsystem = "windows")]
// The parent chooses one immutable installation and one history. The webview never gets a shell.
use serde_json::{json, Value};
use tauri::{Manager, menu::{Menu, MenuItem, Submenu}};
use ftm_reader::{Book, storage::language};
use std::io::Write;
use std::sync::Mutex;

// Closing a native dialog is cancellation. Once a confirmed write has begun,
// keep the window alive until the result (including any residue) is available.
use std::sync::atomic::{AtomicBool, Ordering};
static CLEANING: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "macos")]
mod mac;
#[cfg(any(target_os="macos",windows))]
mod connections;
#[cfg(any(target_os="macos",windows))]
mod cleanup;
#[cfg(any(windows, test))]
mod win_setup;
#[cfg(windows)]
use win_setup as desktop;
#[cfg(target_os = "macos")]
use mac as desktop;

struct Reader {
    book: Option<Book>,
    #[cfg(any(target_os = "macos", windows))]
    standalone: bool,
    #[cfg(any(target_os = "macos", windows))]
    cleanup: cleanup::Session,
    browse: bool,
}

fn open_book() -> Result<Book, &'static str> {
    const USAGE: &str = "ftm-review --native --history 目录 [--round 编号] [--path 文件]";
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--native")) {
        return Err(USAGE);
    }
    let mut history = None;
    let mut round = None;
    let mut file = None;
    while let Some(flag) = args.next() {
        let value = args.next().ok_or(USAGE)?;
        match flag.to_str() {
            Some("--history") if history.is_none() => history = Some(value.into()),
            Some("--round") if round.is_none() => round = Some(value.into_string().map_err(|_| USAGE)?),
            Some("--path") if file.is_none() => file = Some(value.into_string().map_err(|_| USAGE)?),
            _ => return Err(USAGE),
        }
    }
    Ok(Book::native(history.ok_or(USAGE)?, round, file))
}

#[tauri::command]
fn open_brand(target: &str) -> Result<(), &'static str> {
    ftm_reader::mcp::open_brand(target).then_some(()).ok_or("无法打开品牌链接")
}

#[tauri::command]
async fn read_book(app: tauri::AppHandle, request: Value) -> Result<Value, String> {
    if request["op"] == "ui_language" {
        if let Some(value) = request.get("language") {
            let state = app.state::<Mutex<Reader>>();
            let reader = state.lock().map_err(|_| "本地读取器不可用")?;
            #[cfg(any(target_os="macos", windows))]
            if !reader.standalone || reader.browse || CLEANING.load(Ordering::Acquire) {
                return Err("只能从应用首页更改语言。".into());
            }
            language::set(value.as_str().unwrap_or("")).map_err(|e|e.message().to_owned())?;
        }
        let code = language::current();
        // A focus event is a read, not a reason to rebuild native chrome.
        let en = code == "en";
        static APPLIED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
        let selected = if en { 2 } else { 1 };
        if APPLIED.swap(selected, Ordering::AcqRel) == selected {
            return Ok(json!({"data":code}));
        }
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.set_title(if en { "PageWake · Local Review" } else { "文件时光机 · 本地审阅" });
        }
        if let Some(menu) = app.menu() {
            for item in menu.items().unwrap_or_default() {
                let Some(sub) = item.as_submenu() else { continue };
                if let Some(open) = sub.get("history") {
                    if let Some(open) = open.as_menuitem() {
                        let _ = open.set_text(if en { "Open Local History…" } else { "打开已有记录…" });
                    }
                }
                // Keep the platform-supplied commands, shortcuts and window roles.
                let Ok(current) = sub.text() else { continue };
                for (zh, english) in [("文件","File"), ("编辑","Edit"), ("显示","View"), ("窗口","Window"), ("帮助","Help")] {
                    if current == zh || current == english {
                        let _ = sub.set_text(if en { english } else { zh });
                        break;
                    }
                }
            }
        }
        return Ok(json!({"data":code}));
    }
    if request["op"] == "legal" {
        return Ok(json!({"data": {
            "notice": include_str!("../../NOTICE"),
            "license": include_str!("../../LICENSE"),
            "brand": include_str!("../../BRAND_POLICY.md"),
            "mpl": include_str!("../../third_party/MPL-2.0-SOURCES.txt"),
        }}));
    }
    if request["op"] == "fullscreen" {
        let window = app.get_webview_window("main").ok_or("审阅窗口已关闭")?;
        let before = window.is_fullscreen().map_err(|_| "无法读取全屏状态")?;
        if let Some(enter) = request["enabled"].as_bool().filter(|v| *v != before) {
            window.set_fullscreen(enter).map_err(|_| "未能切换全屏，可继续在窗口内阅读")?;
        }
        return Ok(json!({"data":before}));
    }
    if request["op"] == "first_frame" {
        if std::env::var_os("FTM_WINDOW_ACK").is_some() {
            let ready = request["loaded"] == true && app.get_webview_window("main")
                .is_some_and(|window| window.is_visible().unwrap_or(false));
            // A disconnected or timed-out launcher must not terminate this window.
            let mut reply = std::io::stdout().lock();
            let _ = reply.write_all(if ready { b"FTM_OK" } else { b"FTM_NO" });
            let _ = reply.flush();
        }
        return Ok(json!({"data": null}));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let request = if request["op"] == "choose" {
            let Some(dir) = rfd::FileDialog::new().set_title(if language::current()=="en" {"Open Local History"} else {"打开已有记录"}).pick_folder() else {
                return Ok(json!({"data": null}));
            };
            json!({"op": "choose", "directory": dir})
        } else {
            request
        };
        let state = app.state::<Mutex<Reader>>();
        let mut reader = state.lock().map_err(|_| "本地读取器不可用")?;
        if reader.browse && !matches!(request["op"].as_str(),
            Some("catalog" | "titles" | "home" | "project" | "choose" | "changes" | "comparison" | "preview" | "diff")) {
            return Err("浏览模式只可查看本机历史".into());
        }
        #[cfg(any(target_os = "macos", windows))]
        if reader.standalone {
            use ftm_reader::recording;
            #[cfg(windows)]
            if desktop::review_mode().is_some() {
                if request["op"] == "cleanup_exit" { app.exit(0); }
                if !matches!(request["op"].as_str(), Some("catalog" | "home" | "setup_status"))
                    && !request["op"].as_str().is_some_and(|op| op.starts_with("cleanup_")) {
                    return Err("请从开始菜单打开文件时光机。".into());
                }
            }
            if reader.cleanup.removed {
                if request["op"] == "cleanup_exit" { app.exit(0); }
                return Err("应用已经移除，请退出此窗口。".into());
            }
            match request["op"].as_str() {
                Some(op) if op.starts_with("cleanup_") => {
                    CLEANING.store(op == "cleanup_apply", Ordering::Release);
                    let result = reader.cleanup.handle(&request, || rfd::FileDialog::new()
                        .set_title(if language::current()=="en" {"Choose a backup location. A new folder will be created and each file verified."} else {"选择备份位置，将新建文件夹并核验每个文件"}).pick_folder());
                    CLEANING.store(false, Ordering::Release);
                    let data = result?;
                    if data["handoff"] == true { app.exit(0); }
                    return Ok(json!({"data":data}));
                }
                Some("catalog" | "home") => {
                    let projects = recording::library();
                    let setup = (!reader.browse).then(desktop::status);
                    return Ok(json!({"data":{"home":true, "setup":setup, "browse":reader.browse,
                        "error":projects.as_ref().err().map(|e|e.message()),
                        "projects":projects.as_ref().ok()}}));
                }
                Some("storage_save") => {
                    let path = request["path"].as_str().ok_or("请选择文件")?;
                    let name = std::path::Path::new(path).file_name().and_then(|s|s.to_str()).ok_or("无效文件名")?;
                    if name.contains([':', '\\', '/']) { return Err("无效文件名".into()); }
                    let Some(to) = rfd::FileDialog::new().set_title(if language::current()=="en" {"Save a new copy outside the project"} else {"另存到工程外，不覆盖已有文件"})
                        .set_file_name(name).save_file() else { return Ok(json!({"data":null})); };
                    let data = ftm_reader::storage::save_copy(&request, &to).map_err(|e|e.message().to_owned())?;
                    return Ok(json!({"data":data}));
                }
                Some(op) if op.starts_with("storage") => {
                    let data = ftm_reader::storage::handle(&request).map_err(|e|e.message().to_owned())?;
                    return Ok(json!({"data":data}));
                }
                Some("setup_status") => return Ok(json!({"data":desktop::status()})),
                Some("setup") => {
                    let _guard = cleanup::guard_disconnect(&request["confirmed"])?;
                    return Ok(json!({"data":desktop::install(&request["confirmed"])?}));
                }
                Some("project") => {
                    let mut next = recording::library_book(request["id"].as_str().unwrap_or(""),
                        request["round"].as_str().map(String::from)).map_err(|e|e.message().to_owned())?;
                    let data = next.handle(&json!({"op":"catalog"})).map_err(|e|e.message().to_owned())?;
                    reader.book = Some(next);
                    return Ok(json!({"data":data}));
                }
                _ => {}
            }
        }
        if reader.book.is_none() && request["op"] == "choose" {
            reader.book = Some(Book::native(Default::default(), None, None));
        }
        let book = reader.book.as_mut().ok_or("请先选择工程")?;
        Ok(match book.handle(&request) {
            Ok(data) => json!({"data": data}),
            Err(error) => json!({"error": error.message()}),
        })
    }).await.map_err(|_| "读取中断")?
}

fn main() {
    #[cfg(any(target_os = "macos", windows))]
    if let Some(exit) = desktop::dispatch() {
        std::process::exit(exit);
    }
    if std::env::args_os().skip(1).eq(["--self-check"]) {
        println!("ftm-review ok");
        return;
    }
    let browse = std::env::args_os().skip(1).eq(["--browse"]);
    let standalone = cfg!(any(target_os = "macos", windows)) && (browse || std::env::args_os().len() == 1);
    #[cfg(windows)]
    let standalone = standalone || desktop::review_mode().is_some();
    let book = (!standalone).then(|| open_book().unwrap_or_else(|usage| {
        eprintln!("{usage}");
        std::process::exit(2);
    }));
    tauri::Builder::default()
        .manage(Mutex::new(Reader { book, browse, #[cfg(any(target_os = "macos", windows))] standalone,
            #[cfg(any(target_os = "macos", windows))] cleanup:cleanup::Session::default() }))
        .menu(|app| {
            let menu = Menu::default(app)?;
            let open = MenuItem::with_id(app, "history", "打开已有记录…", true, Some("CmdOrCtrl+O"))?;
            // Both desktop targets already have a File menu.
            for item in menu.items()? {
                if let Some(file) = item.as_submenu() {
                    if file.text()? == "File" {
                        file.insert(&open, 0)?;
                        return Ok(menu);
                    }
                }
            }
            let file = Submenu::with_id_and_items(app, "file-menu", "File", true, &[&open])?;
            menu.insert(&file, if cfg!(target_os="macos") { 1 } else { 0 })?;
            Ok(menu)
        })
        .on_menu_event(|app, event| {
            if event.id().as_ref() == "history" {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.eval("window.openHistory()");
                }
            }
        })
        .invoke_handler(tauri::generate_handler![read_book, open_brand])
        .build(tauri::generate_context!())
        .expect("Cannot open reviewer")
        .run(|_app, _event| {
            if CLEANING.load(Ordering::Acquire) {
                match &_event {
                    tauri::RunEvent::ExitRequested { api, .. } => api.prevent_exit(),
                    tauri::RunEvent::WindowEvent { event: tauri::WindowEvent::CloseRequested { api, .. }, .. } =>
                        api.prevent_close(),
                    _ => {}
                }
            }
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                if let Some(window) = _app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }
        });
}
