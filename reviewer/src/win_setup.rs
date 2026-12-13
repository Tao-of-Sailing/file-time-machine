// Per-user Windows package. Paths, plugin commands and deep links are derived locally.
use crate::connections::{self, Plugin};
use semver::Version;
use serde_json::{json, Value};
use std::{env, fs, io, path::{Path, PathBuf}, collections::BTreeMap};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const APP: &str = "文件时光机.exe";
const FILES: [&str;3] = [APP, "WebView2Loader.dll", "第三方说明.zip"];
const NAME: &str = "file-time-machine";
const MARKET: &str = "file-time-machine-local";
const ID: &str = "file-time-machine@file-time-machine-local";
const INDEX: &str = ".agents/plugins/marketplace.json";
const INVALID: &str = "暂时无法核对文件时光机安装目录。请检查访问权限和链接。";
const NEWER: &str = "本机已有更新版。请从开始菜单打开文件时光机，已阻止降级。";
type Files = BTreeMap<&'static str, Vec<u8>>;

struct Setup {
    home: PathBuf,
    base: PathBuf,
    codex: PathBuf,
    version: Version,
    source: PathBuf,
}

pub(super) fn safe(path: &Path) -> Result<()> {
    for part in path.ancestors() {
        match part.symlink_metadata() {
            Ok(m) => {
                #[cfg(windows)]
                let link = std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0;
                #[cfg(not(windows))]
                let link = m.is_symlink();
                if link { return Err(INVALID.into()); }
            }
            Err(e) if e.kind()==io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

pub(super) fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    safe(path)?;
    match fs::read(path) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind()==io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn same_files(root: &Path, files: &Files) -> Result<bool> {
    const CONFLICT:&str="同版本插件存在其他内容。已保留原文件，请核对来源。";
    safe(root)?;
    if !root.try_exists()? {return Ok(false)}
    let mut stack=vec![root.to_owned()];
    let mut matched=0;
    while let Some(dir)=stack.pop(){
        for entry in fs::read_dir(dir)? {
            let path=entry?.path();
            safe(&path)?;
            let rel=path.strip_prefix(root)?;
            if path.is_dir() && files.keys().any(|key|Path::new(key).starts_with(rel)&&Path::new(key)!=rel) {
                stack.push(path);
                continue;
            }
            let name=rel.to_str().ok_or(INVALID)?.replace('\\',"/");
            let expected=files.get(name.as_str()).ok_or(CONFLICT)?;
            if !path.is_file(){return Err(CONFLICT.into())}
            let actual=fs::read(path)?;
            if actual==*expected {matched+=1}
            else if !actual.is_empty() && !(name.ends_with(".json") && actual==b"{}"){
                return Err(CONFLICT.into());
            }
        }
    }
    Ok(matched==files.len())
}

fn version() -> Version {
    let cfg: Value = serde_json::from_str(include_str!("../tauri.windows.conf.json")).unwrap();
    Version::parse(cfg["version"].as_str().unwrap()).unwrap()
}

// Both transports serve the same embedded panel. Neither requires the other
// host's plugin folder or a downloaded copy of the application.
fn launcher(version:&Version) -> String {
    let definition:Value=serde_json::from_str(include_str!("../../integrations/file-time-machine/plugin.json")).unwrap();
    include_str!("../../integrations/file-time-machine/launcher.html")
        .replace(&format!("version: {}",definition["version"]),&format!("version: \"{version}\""))
}

impl Setup {
    #[cfg(windows)]
    fn new() -> Result<Self> {
        let folder = |key| env::var_os(key).map(PathBuf::from).filter(|p|p.is_absolute()).ok_or(INVALID);
        let home=folder("USERPROFILE")?;
        let codex=env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(||home.join(".codex"));
        Ok(Self { home,base:folder("LOCALAPPDATA")?.join("FileTimeMachinePlugin"),codex,
            source:env::current_exe()?.parent().ok_or(INVALID)?.to_owned(),version:version() })
    }
    fn app(&self) -> PathBuf {self.base.join("app").join(self.version.to_string())}
    fn market(&self) -> PathBuf {self.base.join("marketplace")}
    fn target(&self) -> PathBuf {self.market().join(format!("plugins/{NAME}-{}",self.version))}
    fn cache(&self) -> PathBuf {self.codex.join("plugins/cache").join(MARKET).join(NAME)}
    fn plugin(&self) -> Files {
        let definition:Value=serde_json::from_str(include_str!("../../integrations/file-time-machine/plugin.json")).unwrap();
        let launcher=launcher(&self.version);
        let manifest=json!({"name":NAME,"version":self.version.to_string(),"author":definition["author"],
            "description":definition["description"],"interface":definition["extensions"]["com.openai"]["interface"],
            "skills":"./skills/","mcpServers":"./.mcp.json","hooks":"./hooks/hooks.json"});
        let exe=self.app().join(APP);
        let server=json!({"mcpServers":{"history":{"type":"stdio","command":exe,"args":["--mcp"]}}});
        let mut hooks:Value=serde_json::from_str(include_str!("../../integrations/file-time-machine/hooks/hooks.json")).unwrap();
        let command=format!("& '{}' --hook",exe.to_string_lossy().replace('\'',"''"));
        for groups in hooks["hooks"].as_object_mut().unwrap().values_mut() {
            let item=&mut groups[0]["hooks"][0];
            item["command"]=json!(command);
            item["commandWindows"]=json!(command);
        }
        BTreeMap::from([(".codex-plugin/plugin.json",manifest.to_string().into_bytes()),
            ("launcher.html",launcher.into_bytes()),(".mcp.json",server.to_string().into_bytes()),
            ("hooks/hooks.json",hooks.to_string().into_bytes()),
            ("skills/task-history/SKILL.md",include_bytes!("../../integrations/file-time-machine/skills/task-history/SKILL.md").to_vec())])
    }

    fn antigravity(&self) -> Result<Plugin> {
        let mut info:Value=serde_json::from_str(include_str!("../../integrations/antigravity/plugin.json"))?;
        info["version"]=json!(self.version.to_string());
        let files=Files::from([
            ("plugin.json",info.to_string().into_bytes()),
            ("mcp_config.json",include_bytes!("../../integrations/antigravity/mcp_config.json").to_vec()),
            ("hooks.json",include_bytes!("../../integrations/antigravity/hooks.json").to_vec()),
            ("skills/task-history/SKILL.md",include_bytes!("../../integrations/antigravity/skills/task-history/SKILL.md").to_vec()),
            ("assets/icon.png",include_bytes!("../icons/icon.png").to_vec()),
        ]);
        // Only the trusted build version is interpolated. Resolve the profile
        // inside PowerShell so spaces and metacharacters never become code.
        let command=connections::ag_command(&self.app().join(APP),Some(&self.version))?;
        Ok(Plugin::new(self.home.clone(),self.app().join(APP),command,files)?)
    }

    fn app_intact(&self) -> Result<bool> {
        let app=self.app();
        for name in FILES {
            let dest=app.join(name);
            safe(&dest)?;
            if !dest.is_file() || (app!=self.source && read(&dest)?!=read(&self.source.join(name))?) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn ag_state(&self) -> Result<Value> {
        self.reject_newer(&self.base.join("app"))?;
        let state=self.antigravity()?.inspect()?;
        if state["action"]=="ready" && !self.app_intact()? {
            return Ok(json!({"action":"repair","version":self.version.to_string(),
                "message":"应用文件缺失或不一致，请用原下载文件修复。"}));
        }
        Ok(state)
    }

    fn change_ag(&self, confirmed:&Value, remove:bool) -> Result<()> {
        if &self.ag_state()?!=confirmed {return Err(connections::CHANGED.into())}
        let plugin=self.antigravity()?;
        let state=plugin.inspect()?;
        if !remove {
            if !matches!(confirmed["action"].as_str(),Some("install"|"upgrade"|"repair")){
                return Err(connections::CHANGED.into());
            }
            self.ensure_app()?;
            if state["action"]=="ready" {return Ok(())}
        }
        plugin.change(&state,remove)?;
        Ok(())
    }

    fn index(&self) -> Result<Value> {
        let Some(bytes)=read(&self.market().join(INDEX))? else {
            return Ok(json!({"name":MARKET,"interface":{"displayName":"文件时光机 · 本机"},"plugins":[]}));
        };
        let data:Value=serde_json::from_slice(&bytes).map_err(|_|"本机市场清单不可读，已保留原文件。")?;
        if data["name"]!=MARKET || !data["plugins"].is_array(){return Err("同名市场来源异常，请核对 Codex 设置。".into())}
        Ok(data)
    }

    fn config(&self) -> Result<toml::Table> {
        if !self.codex.is_absolute() {return Err(INVALID.into())}
        let bytes=read(&self.codex.join("config.toml"))?.unwrap_or_default();
        let config=std::str::from_utf8(&bytes).ok().and_then(|s|s.parse::<toml::Table>().ok())
            .ok_or("无法解析 Codex 配置，请先检查 config.toml。")?;
        if let Some(m)=config.get("marketplaces").and_then(|v| v.get(MARKET)){
            let path=m.get("source").and_then(|v|v.as_str()).ok_or(INVALID)?;
            let plain=path.strip_prefix(r"\\?\").unwrap_or(path);
            if m.get("source_type").and_then(|v|v.as_str())!=Some("local") ||
                !plain.eq_ignore_ascii_case(&self.market().to_string_lossy()){
                return Err("同名市场指向其他位置，请先核对 Codex 来源。".into());
            }
        }
        Ok(config)
    }

    fn reject_newer(&self,root:&Path) -> Result<()> {
        safe(root)?;
        if root.try_exists()? {
            for item in fs::read_dir(root)? {
                if Version::parse(&item?.file_name().to_string_lossy()).is_ok_and(|v|v>self.version){
                    return Err(NEWER.into());
                }
            }
        }
        Ok(())
    }

    fn previous(&self) -> Result<Option<Version>> {
        let data=self.index()?;
        let mut rows=data["plugins"].as_array().unwrap().iter().filter(|v|v["name"]==NAME);
        let mut previous=None;
        if let Some(entry)=rows.next() {
            if rows.next().is_some() || entry["source"]["source"]!="local" {return Err(INVALID.into())}
            let v=entry["source"]["path"].as_str().and_then(|s|s.strip_prefix("./plugins/file-time-machine-")).ok_or(INVALID)?;
            previous=Some(Version::parse(v).map_err(|_|INVALID)?);
        }
        self.reject_newer(&self.cache())?;
        self.reject_newer(&self.base.join("app"))?;
        if previous.as_ref().is_some_and(|v|v>&self.version){return Err(NEWER.into())}
        Ok(previous)
    }

    fn inspect(&self) -> Result<Value> {
        let current=self.version.to_string();
        let config=self.config()?;
        let registered=config.get("plugins").and_then(|v|v.get(ID));
        let previous=self.previous()?;
        let enabled=registered.and_then(|p|p.get("enabled")).and_then(|v|v.as_bool());
        if enabled==Some(false){
            return Ok(json!({"action":"disabled","version":previous.map(|v|v.to_string()),"message":"插件已停用。请在 Codex 中启用，无需重装。"}));
        }
        if let Some(v)=previous.as_ref().filter(|v|*v<&self.version){
            return Ok(json!({"action":"upgrade","from":v.to_string(),"version":current,
                "message":"将更新本机应用与 Codex 插件。保留历史、项目开关及单聊暂停状态。"}));
        }
        if previous.is_none() && registered.is_none() {
            return Ok(json!({"action":"install","version":current}));
        }
        let repair=|reason:&str|json!({"action":"repair","version":current,"message":reason});
        if !self.app_intact()? {
            return Ok(repair("应用文件缺失或不一致，请用原下载文件修复。"));
        }
        let plugin=self.plugin();
        if previous.is_none() || !same_files(&self.target(),&plugin)? {
            return Ok(repair("注册目录、启动路径或插件内容不完整。修复将保留原文件备份。"));
        }
        // The Codex install link can register only the plugin. Still verify its exact cache.
        if enabled!=Some(true){
            return Ok(self.connect());
        }
        let cached=self.cache().join(&current);
        safe(&cached)?;
        if !cached.try_exists()? { return Ok(self.connect()); }
        if !same_files(&cached,&plugin)? {
            let mut state=repair("插件缓存尚未就绪。若刚升级，请先在 Codex 中确认安装。");
            state["can_connect"]=json!(true);
            return Ok(state);
        }
        let reviews=config.get("hooks").and_then(|v|v.get("state"));
        let missing=["user_prompt_submit","stop","interrupt"].iter().any(|event|{
            let key=format!("{ID}:hooks/hooks.json:{event}:0:0");
            reviews.and_then(|v|v.get(&key)).and_then(|v|v.get("trusted_hash")).is_none()
        });
        Ok(json!({"action":"ready","version":current,"check_hooks":missing}))
    }

    fn awaiting_confirmation(&self) -> Result<bool> {
        let state=self.inspect()?;
        if state["action"]=="ready" { return Ok(false); }
        if state["action"]!="connect" && state["can_connect"]!=true {
            return Err(connections::CHANGED.into());
        }
        Ok(true)
    }

    fn connect(&self) -> Value {
        connections::connect(&self.version.to_string())
    }

    fn status(&self, codex:bool, antigravity:bool) -> Value {
        use ftm_reader::desktop::{evidence_for,Host};
        let notice=|e:Box<dyn std::error::Error>|json!({"action":"notice","message":e.to_string()});
        let binary=self.app().join(APP);
        let evidence=|host| if safe(&binary).is_ok() {evidence_for(host,&binary)} else {json!({})};
        json!({"hosts":[
            {"id":"codex","name":"Codex","detected":codex,"state":self.inspect().unwrap_or_else(notice),"evidence":evidence(Host::Codex)},
            {"id":"antigravity","name":"Antigravity Desktop","detected":antigravity,
                "state":self.ag_state().unwrap_or_else(notice),"evidence":evidence(Host::Antigravity)}
        ],"windows":true})
    }
}

fn replace(path:&Path, bytes:&[u8]) -> Result<()> {
    use io::Write;
    safe(path)?;
    let dir=path.parent().ok_or(INVALID)?;
    fs::create_dir_all(dir)?;
    let tmp=dir.join(format!(".ftm-{}.tmp",std::process::id()));
    let mut out=fs::File::create_new(&tmp)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    drop(out);
    fs::rename(tmp,path)?;
    Ok(())
}

impl Setup {
    fn ensure_app(&self) -> Result<()> {
        self.reject_newer(&self.base.join("app"))?;
        let app=self.app();
        for name in FILES {
            safe(&self.source.join(name))?;
            if !self.source.join(name).is_file(){return Err("缺少应用资源，请从原下载文件修复。".into())}
        }
        if app!=self.source {
            for file in FILES {
                let data=read(&self.source.join(file))?.ok_or("原程序缺少资源，请从下载文件重新打开。")?;
                if read(&app.join(file))?.as_ref()!=Some(&data) {
                    replace(&app.join(file),&data).map_err(|_|"应用文件无法更新。请关闭旧窗口和 Codex 后重试。")?;
                }
            }
        }
        Ok(())
    }

    fn deploy(&self, confirmed:&Value) -> Result<()> {
        if *confirmed!=self.inspect()? || !matches!(confirmed["action"].as_str(),Some("install"|"upgrade"|"repair")){
            return Err("安装状态已变化，请刷新后核对。".into());
        }
        let mut index=self.index()?;
        let source=format!("./plugins/{NAME}-{}",self.version);
        let entries=index["plugins"].as_array_mut().ok_or(INVALID)?;
        entries.retain(|row|row["name"]!=NAME);
        entries.push(json!({"name":NAME,"source":{"source":"local","path":source},
            "policy":{"installation":"AVAILABLE","authentication":"ON_INSTALL"},"category":"Productivity"}));
        let plugin=self.plugin();
        let target=self.target();
        let cached=self.cache().join(self.version.to_string());
        let publish=!same_files(&target,&plugin)?;
        let move_source=publish && target.try_exists()?;
        let move_cache=!same_files(&cached,&plugin)? && cached.try_exists()?;
        if (move_source||move_cache) && confirmed["action"]!="repair" {return Err(INVALID.into())}
        self.ensure_app()?;
        let stage=self.base.join(format!(".repair-{}-{}-{}",self.version,std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()));
        fs::create_dir(&stage)?;
        let index_path=self.market().join(INDEX);
        if confirmed["action"]=="repair" && index_path.try_exists()? {
            fs::copy(&index_path,stage.join("marketplace.json"))?;
        }
        let new=stage.join("new");
        if publish {
            for (file,data) in plugin {replace(&new.join(file),&data)?;}
            fs::create_dir_all(target.parent().ok_or(INVALID)?)?;
        }
        let source=stage.join("source");
        let cache=stage.join("cache");
        let mut published=false;
        let result=(|| -> Result<()> {
            if move_source {fs::rename(&target,&source)?;}
            if move_cache {fs::rename(&cached,&cache)?;}
            if publish {
                fs::rename(&new,&target)?;
                published=true;
            }
            replace(&index_path,&serde_json::to_vec(&index)?)
        })();
        if result.is_err() {
            if published {fs::rename(&target,&new)?;}
            if source.try_exists()? {fs::rename(source,target)?;}
            if cache.try_exists()? {fs::rename(cache,cached)?;}
        }
        let _=fs::remove_dir(stage); // Keep nonempty backups.
        result
    }

    fn link(&self) -> Result<String> {
        Ok(connections::codex_link(&self.market().join(INDEX))?)
    }

    fn check_codex_removed(&self) -> Result<()> {
        if self.config()?.get("plugins").and_then(|p|p.get(ID)).is_some(){
            return Err("请先在 Codex 中移除文件时光机。".into());
        }
        Ok(())
    }

    fn unlist(&self) -> Result<()> {
        self.check_codex_removed()?;
        let mut index=self.index()?;
        let entries=index["plugins"].as_array_mut().ok_or(INVALID)?;
        let before=entries.len();
        entries.retain(|e|e["name"]!=NAME);
        if entries.len()!=before { replace(&self.market().join(INDEX),&serde_json::to_vec(&index)?)?; }
        Ok(())
    }

    #[cfg(test)]
    fn remove_files(&self)->Result<()> {
        self.check_codex_removed()?;
        if self.antigravity()?.managed()?{return Err(INVALID.into())}
        let p=self.profile();
        let sources=p.sources()?;
        let files=installed_apps(&p)?;
        p.clear_sources(&sources)?;
        files.remove()?;
        Ok(())
    }

    fn profile(&self)->crate::cleanup::Profile{
        crate::cleanup::Profile{home:self.home.clone(),codex:self.codex.clone(),base:self.base.clone(),
            app:self.app(),other:None,windows:true,version:self.version.clone()}
    }

}

#[cfg(windows)]
#[path="win_shell.rs"]
mod shell;

#[cfg(windows)]
pub fn status()->Value {
    shell::status()
}

#[cfg(windows)]
pub fn install(confirmed:&Value)->std::result::Result<Value,String> {
    shell::install(confirmed).map_err(|e|e.to_string())
}

#[cfg(windows)]
pub fn dispatch()->Option<i32>{shell::dispatch()}

#[cfg(test)]
#[path="win_setup_tests.rs"]
mod tests;

use crate::cleanup::{inventory::{Files as Installed,items,read as checked_bytes},Profile,Result as Checked};

pub fn verify_plugin(p:&Profile,root:&Path,v:&Version)->Checked<()>{
    let setup=Setup{home:p.home.clone(),codex:p.codex.clone(),base:p.base.clone(),version:v.clone(),source:p.app.clone()};
    let mut expected=setup.plugin();
    // Older packages had a different panel. Their hook commands must still
    // match this user's versioned application, including quoted paths.
    if v!=&p.version {
        let actual=checked_bytes(&root.join("launcher.html"))?;
        if !actual.windows("<title>文件时光机</title>".len()).any(|s|s=="<title>文件时光机</title>".as_bytes()){
            return Err(INVALID.into())
        }
        expected.insert("launcher.html",actual);
        let skill=checked_bytes(&root.join("skills/task-history/SKILL.md"))?;
        if !skill.starts_with(b"---\nname: task-history\n"){return Err(INVALID.into())}
        expected.insert("skills/task-history/SKILL.md",skill);
    }
    same_files(root,&expected).map_err(|e|e.to_string())?;
    Ok(())
}

fn installed_apps(p:&Profile) -> Checked<Installed> {
    let root=p.base.join("app");
    let mut files=Installed::default();
    if !p.app.is_dir(){return Err("未找到当前安装。请从开始菜单打开已安装的版本。".into())}
    let loader=checked_bytes(&p.app.join(FILES[1]))?;
    for name in items(&root)?{
        let Ok(v)=Version::parse(&name) else {continue};
        if v>p.version {return Err(NEWER.into())}
        let dir=root.join(name);
        files.tree(&dir,&FILES)?;
        if dir!=p.app {
            let exe=checked_bytes(&dir.join(APP))?;
            let notices=checked_bytes(&dir.join(FILES[2]))?;
            let utf16=|text:&str| text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
            let contains=|text:&str|{let key=utf16(text);exe.windows(key.len()).any(|w|w==key)};
            if !exe.starts_with(b"MZ") || !contains("文件时光机") || !contains(&v.to_string())
                || checked_bytes(&dir.join(FILES[1]))?!=loader || !notices.starts_with(b"PK") {
                return Err(format!("无法核对旧应用 {}，请先检查。",dir.display()));
            }
        }
    }
    Ok(files)
}

#[cfg(windows)]
pub fn profile()->Checked<Profile>{ Setup::new().map(|s|s.profile()).map_err(|e|e.to_string()) }

#[cfg(windows)]
pub fn application(p:&Profile)->Checked<Installed>{ installed_apps(p) }

#[cfg(windows)]
pub fn check_application(p:&Profile)->Checked<()>{
    let s=Setup::new().map_err(|e|e.to_string())?;
    if s.profile()!=*p || s.source==s.app() || checked_bytes(&env::current_exe().map_err(|e|e.to_string())?)?!=checked_bytes(&p.app.join(APP))?
        || checked_bytes(&s.source.join(FILES[1]))?!=checked_bytes(&p.app.join(FILES[1]))? {
        return Err("当前应用与安装副本不一致。请从开始菜单打开文件时光机重试。".into())
    }
    shell::verify_registration(&s).map_err(|e|e.to_string())?;
    Ok(())
}

#[cfg(windows)]
pub fn remove_application(p:&Profile,files:&Installed)->Checked<()>{
    let s=Setup::new().map_err(|e|e.to_string())?;
    if s.profile()!=*p {return Err(INVALID.into())}
    shell::remove_integration(&s,files).map_err(|e|e.to_string())
}

#[cfg(windows)]
pub fn unregister(market:bool)->Checked<()>{
    shell::unregister(market).map_err(|e|e.to_string())
}

#[cfg(windows)]
pub fn handoff(purge:bool)->Checked<bool>{
    shell::transfer(purge).map_err(|e|e.to_string())
}

#[cfg(windows)]
pub fn review_mode()->Option<&'static str>{
    let mode=match env::args().nth(1).as_deref(){
        Some("--review-remove")=>"app",
        Some("--review-purge")=>"purge",
        _=>return None,
    };
    let exe=env::current_exe().ok()?;
    let dir=exe.parent()?;
    (env::args_os().len()==2 && dir.parent()==Some(env::temp_dir().as_path())
        && dir.file_name()?.to_str()?.starts_with("ftm-remove-") && exe.file_name()?=="review.exe").then_some(mode)
}
