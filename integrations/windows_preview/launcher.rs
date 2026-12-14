#![windows_subsystem = "windows"]
// The GNU Windows build imports WebView2Loader.dll before main. Keep the
// download independent of that DLL, and stage only the three built-in files.
use std::{env,fs,io,process::Command,path::PathBuf,ffi::OsStr,os::windows::ffi::OsStrExt};
const APP:&str="文件时光机.exe";
const FILES:[(&str,&[u8]);3]=[
    (APP,include_bytes!(env!("FTM_APP"))),
    ("WebView2Loader.dll",include_bytes!(env!("FTM_LOADER"))),
    ("第三方说明.zip",include_bytes!(env!("FTM_NOTICES"))),
];

#[link(name="user32")]
extern "system" {
    fn MessageBoxW(owner:isize,text:*const u16,title:*const u16,style:u32)->i32;
}

fn launch()->io::Result<()> {
    let local=env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p|p.is_absolute())
        .ok_or_else(||io::Error::other("找不到当前用户的程序目录。\nThe local app folder for this user is unavailable."))?;
    let stage=local.join(format!("FileTimeMachine-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    fs::create_dir(&stage)?;
    let result=(||{
        for (name,data) in FILES {
            use io::Write;
            fs::File::create_new(stage.join(name))?.write_all(data)?;
        }
        let status=Command::new(stage.join(APP)).current_dir(&stage).status()?;
        if !status.success(){return Err(io::Error::other(format!("审阅窗口退出异常（{status}）。请核对 Microsoft Edge WebView2 运行时及系统提示。\nThe viewer stopped unexpectedly. Check the Microsoft Edge WebView2 Runtime and any system alerts.")))}
        Ok(())
    })();
    for (name,_) in FILES {let _=fs::remove_file(stage.join(name));}
    let _=fs::remove_dir(stage);
    result
}

fn main(){
    if let Err(error)=launch(){
        let wide=|s:&str|OsStr::new(s).encode_wide().chain(Some(0)).collect::<Vec<u16>>();
        unsafe{MessageBoxW(0,wide(&error.to_string()).as_ptr(),wide("文件时光机 · File Time Machine").as_ptr(),0x10);}
        std::process::exit(1);
    }
}
