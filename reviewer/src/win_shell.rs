use super::*;
use std::{os::windows::process::CommandExt, process::Command, ptr::null_mut};
use windows::{core::{Interface,HSTRING,PCWSTR},Win32::{
    System::{Com::*, Registry::*}, UI::{Shell::*,WindowsAndMessaging::SW_SHOWNORMAL},
}};
use ftm_reader::win_install::lock_private_directory;

const UNINSTALL:&str=r"Software\Microsoft\Windows\CurrentVersion\Uninstall\FileTimeMachine.TaoS";

fn cli()->Option<PathBuf>{
    env::split_paths(&env::var_os("PATH")?).filter(|p|p.is_absolute())
        .map(|p|p.join("codex.exe")).find(|p|p.is_file())
}

fn run(exe:&Path,args:&[&str])->Result<()> {
    let result=Command::new(exe).args(args).creation_flags(0x08000000).output()?;
    if !result.status.success(){return Err("Codex 未完成操作。请检查本机插件状态后刷新。".into())}
    Ok(())
}

fn shortcuts(s:&Setup,remove:bool)->Result<()> {
    let exe=s.app().join(APP);
    let apps=s.base.join("app");
    // These COM objects stay on the setup thread.
    unsafe {
        CoInitializeEx(None,COINIT_APARTMENTTHREADED).ok()?;
        struct Scope;
        impl Drop for Scope{fn drop(&mut self){unsafe{CoUninitialize()}}}
        let _scope=Scope;
        for id in [FOLDERID_Desktop,FOLDERID_Programs] {
            let known=SHGetKnownFolderPath(&id,KF_FLAG_DEFAULT,None)?;
            let path=known.to_string();
            CoTaskMemFree(Some(known.0.cast()));
            let file=PathBuf::from(path?).join("文件时光机.lnk");
            safe(&file)?;
            let link:IShellLinkW=CoCreateInstance(&ShellLink,None,CLSCTX_INPROC_SERVER)?;
            let persist:IPersistFile=link.cast()?;
            let key=HSTRING::from(file.as_os_str());
            if file.try_exists()? {
                persist.Load(&key,STGM_READ)?;
                let mut buf=[0u16;32768];
                link.GetPath(&mut buf,null_mut(),SLGP_RAWPATH.0 as u32)?;
                let dest=PathBuf::from(PCWSTR(buf.as_ptr()).to_string()?);
                if dest.parent().and_then(Path::parent)!=Some(apps.as_path())
                    || dest.parent().and_then(Path::file_name).and_then(|v|v.to_str())
                        .and_then(|v|Version::parse(v).ok()).is_none_or(|v|v>s.version)
                    || dest.file_name()!=Some(std::ffi::OsStr::new(APP)){
                    if remove{continue}
                    return Err("已有同名快捷方式指向其他程序，请先核对。".into());
                }
            }
            if remove {
                if file.try_exists()?{fs::remove_file(&file)?}
                continue
            }
            let target=HSTRING::from(exe.as_os_str());
            link.SetPath(&target)?;
            link.SetArguments(&HSTRING::new())?;
            link.SetWorkingDirectory(&HSTRING::from(s.app().as_os_str()))?;
            link.SetDescription(&HSTRING::from("文件时光机"))?;
            link.SetIconLocation(&target,0)?;
            persist.Save(&key,true)?;
        }
    }
    Ok(())
}

fn registration(s:&Setup,remove:bool)->Result<()> {
    let path=HSTRING::from(UNINSTALL);
    unsafe{
        if remove {
            let rv=RegDeleteKeyW(HKEY_CURRENT_USER,&path);
            if rv.0!=2{rv.ok()?}
            return Ok(());
        }
        let mut key=HKEY::default();
        RegCreateKeyExW(HKEY_CURRENT_USER,&path,None,PCWSTR::null(),REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,None,&mut key,None).ok()?;
        struct Key(HKEY);
        impl Drop for Key{fn drop(&mut self){unsafe{let _=RegCloseKey(self.0);}}}
        let _guard=Key(key);
        let exe=s.app().join(APP);
        for (item,value) in [
            ("DisplayName","文件时光机".to_owned()),("DisplayVersion",s.version.to_string()),
            ("Publisher","航道 Tao.S".to_owned()),("InstallLocation",s.app().display().to_string()),
            ("DisplayIcon",format!("\"{}\",0",exe.display())),
            ("UninstallString",format!("\"{}\" --uninstall",exe.display()))]{
            let bytes:Vec<u8>=value.encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect();
            RegSetValueExW(key,&HSTRING::from(item),None,REG_SZ,Some(&bytes)).ok()?;
        }
    }
    Ok(())
}

fn detected()->(bool,bool){
    // A codex.exe on PATH might just be the CLI. Check the desktop URL handler.
    let protocol=unsafe{
        let mut key=HKEY::default();
        let ok=RegOpenKeyExW(HKEY_CLASSES_ROOT,&HSTRING::from(r"codex\shell\open\command"),None,KEY_READ,&mut key).is_ok();
        if ok { let _=RegCloseKey(key); }
        ok
    };
    let dirs=[env::var_os("LOCALAPPDATA").map(|p|PathBuf::from(p).join("Programs")),
        env::var_os("ProgramFiles").map(PathBuf::from)];
    let exists=|relative:&str|dirs.iter().flatten().any(|p|p.is_absolute() && p.join(relative).is_file());
    (protocol||exists("Codex/Codex.exe"),exists("Antigravity/Antigravity.exe")||exists("Antigravity2/Antigravity.exe"))
}

pub(super) fn status()->Value{
    let (codex,ag)=detected();
    let mut data=match Setup::new() {
        Ok(s)=>s.status(codex,ag),
        Err(e)=>json!({"error":e.to_string(),"hosts":[],"windows":true}),
    };
    data["review"]=json!(review_mode());
    data
}

fn open_codex(s:&Setup)->Result<()> {
    let url=HSTRING::from(s.link()?);
    let opened=unsafe{ShellExecuteW(None,PCWSTR::null(),&url,PCWSTR::null(),PCWSTR::null(),SW_SHOWNORMAL)};
    if opened.0 as usize<=32{return Err("无法打开 Codex，请确认桌面版已安装。".into())}
    Ok(())
}

pub(super) fn install(request:&Value)->Result<Value>{
    let s=Setup::new()?;
    let initial=status();
    let (state,remove)=connections::confirmed(&initial,request)?;
    let ag=request["host"]=="antigravity";
    if !ag && request["operation"]=="connect" {
        if s.inspect()?!=*state || !s.awaiting_confirmation()? {return Err(connections::CHANGED.into())}
        open_codex(&s)?;
        return Ok(status())
    }
    safe(&s.base)?;
    if !s.base.try_exists()?{fs::create_dir(&s.base)?}
    let _dir=lock_private_directory(&s.base).map_err(|_|INVALID)?;
    if ag {
        s.change_ag(state,remove)?;
    } else if remove {
        if s.inspect()?!=*state{return Err(connections::CHANGED.into())}
        if s.config()?.get("plugins").and_then(|v|v.get(ID)).is_some(){
            if let Some(exe)=cli(){
                run(&exe,&["plugin","remove",ID])?;
            }else{
                open_codex(&s)?;
                return Err("请在 Codex 中移除文件时光机插件，返回这里再确认解除。".into());
            }
        }
        s.unlist()?;
    } else {
        s.deploy(state)?;
    }
    if !remove {
        registration(&s,false)?;
        shortcuts(&s,false)?;
        if !ag && s.awaiting_confirmation()? {
            open_codex(&s)?;
        }
    }
    Ok(status())
}


// Only an installed copy can transfer control. The copy has no delete switch.
// It opens the same review page and still requires a final human decision.
pub(super) fn transfer(purge:bool)->Result<bool>{
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    let s=Setup::new()?;
    if s.source!=s.app(){return Ok(false)}
    s.previous()?;
    let name=format!("ftm-remove-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos());
    let parent=env::temp_dir();
    let temp=parent.join(&name);
    safe(&temp)?;
    fs::create_dir(&temp)?;
    let _guard=lock_private_directory(&temp).map_err(|_|INVALID)?;
    for (source,target) in [(APP,"review.exe"),(FILES[1],FILES[1])] {
        let bytes=crate::cleanup::inventory::read(&s.app().join(source))?;
        use std::io::Write;
        fs::File::create_new(temp.join(target))?.write_all(&bytes)?;
        if crate::cleanup::inventory::read(&temp.join(target))?!=bytes{return Err(INVALID.into())}
    }
    let mode=if purge {"--review-purge"}else{"--review-remove"};
    let mut buf=[0u16;32768];
    let n=unsafe{GetSystemDirectoryW(Some(&mut buf))} as usize;
    if n==0||n>=buf.len(){return Err(INVALID.into())}
    let cmd=PathBuf::from(String::from_utf16(&buf[..n])?).join("cmd.exe");
    // No shell input from the user, registry or environment. The generated
    // ASCII directory name contains only digits and dashes after the prefix.
    // Wait for the image to exit before unlinking just the two temporary files.
    Command::new(cmd).current_dir(&temp).creation_flags(0x08000000)
        .args(["/d","/q","/c"]).raw_arg(format!(
        r#"start "" /wait .\review.exe {mode} & del /q .\review.exe .\WebView2Loader.dll & cd .. & rd .\{name}"#))
        .spawn()?;
    Ok(true)
}

pub(super) fn verify_registration(s:&Setup)->Result<bool>{
    let mut key=HKEY::default();
    unsafe{
        let rv=RegOpenKeyExW(HKEY_CURRENT_USER,&HSTRING::from(UNINSTALL),None,KEY_READ,&mut key);
        if rv.0==2{return Ok(false)}
        rv.ok()?;
        let result=(||->Result<()>{
            for (field,expected) in [
                ("DisplayName","文件时光机".to_owned()),("Publisher","航道 Tao.S".to_owned()),
                ("InstallLocation",s.app().display().to_string()),
                ("UninstallString",format!("\"{}\" --uninstall",s.app().join(APP).display()))]{
                let mut buf=[0u16;32768];
                let mut size=std::mem::size_of_val(&buf) as u32;
                RegGetValueW(key,PCWSTR::null(),&HSTRING::from(field),RRF_RT_REG_SZ,None,
                    Some(buf.as_mut_ptr().cast()),Some(&mut size)).ok()?;
                if PCWSTR(buf.as_ptr()).to_string()?!=expected{
                    return Err("系统卸载信息指向其他应用或版本，已保留。".into());
                }
            }
            Ok(())
        })();
        let _=RegCloseKey(key);
        result?;
    }
    Ok(true)
}

pub(super) fn unregister(market:bool)->Result<()>{
    let exe=cli().ok_or("请先在 Codex 的插件管理中移除文件时光机和专用本地市场，再返回重试。")?;
    if market {run(&exe,&["plugin","marketplace","remove",MARKET])}
    else {run(&exe,&["plugin","remove",ID])}
}

pub(super) fn remove_integration(s:&Setup,files:&crate::cleanup::inventory::Files)->Result<()>{
    let _guard=lock_private_directory(&s.base).map_err(|_|INVALID)?;
    if s.config()?.get("plugins").and_then(|p|p.get(ID)).is_some() || s.antigravity()?.managed()?{
        return Err("插件仍在使用本应用，请先解除接入。".into());
    }
    shortcuts(s,true)?;
    files.remove()?;
    let _=fs::remove_dir(s.base.join("app"));
    if verify_registration(s)? {registration(s,true)?}
    if verify_registration(s)? || s.app().try_exists()? {return Err("本机安装仍有残留，请重新检查。".into())}
    Ok(())
}

pub(super) fn dispatch()->Option<i32>{
    let arg=env::args().nth(1)?;
    match arg.as_str(){
        "--cli"=>Some(if ftm_reader::cli::run(env::args().skip(2).collect())==std::process::ExitCode::SUCCESS{0}else{1}),
        "--hook"=>{ftm_reader::hook::run(env::args().skip(2));Some(0)}
        "--mcp"|"--antigravity-mcp"=>{
            let ag=arg=="--antigravity-mcp";
            let v=version();
            let root=if ag {Ok(PathBuf::new())} else {Setup::new().map(|s|s.target())};
            Some(if root.is_ok_and(|path|ftm_reader::mcp::serve_installed(path,launcher(&v),v.to_string(),ag).is_ok()){0}else{1})
        }
        "--connections"=>{println!("{}",status());Some(0)}
        "--install-status"=>{println!("{}",status()["hosts"][0]["state"]);Some(0)}
        "--uninstall"=>{
            if let Err(error)=transfer(false).and_then(|ok|if ok{Ok(())}else{Err("请从 Windows 已安装的应用中卸载。".into())}){
                let en=ftm_reader::storage::language::current()=="en";
                let detail=error.to_string();
                let message=match (en,detail.as_str()){
                    (true,"请从 Windows 已安装的应用中卸载。")=>"Uninstall File Time Machine from Installed apps in Windows Settings.",
                    (true,INVALID)=>"Unable to verify the installation folder. Check its permissions and links.",
                    _=>&detail,
                };
                rfd::MessageDialog::new().set_title(if en {"File Time Machine · Uninstall incomplete"} else {"文件时光机 · 未完成卸载"})
                    .set_description(message).show();
                return Some(1)
            }
            Some(0)
        }
        _=>None,
    }
}
