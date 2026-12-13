use super::*;

struct Sample(PathBuf);
impl Drop for Sample {
    fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}
}

fn sample() -> Result<(Sample,Setup)> {
    let root=env::temp_dir().canonicalize()?.join(format!("ftm 安装 '目录-{}-{}",
        std::process::id(),std::thread::current().name().unwrap().split("::").last().unwrap()));
    fs::create_dir(&root)?;
    let s=Setup{home:root.clone(),base:root.join("FileTimeMachinePlugin"),codex:root.join(".codex"),
        source:root.join("下载"),version:version()};
    fs::create_dir(&s.source)?;
    for name in FILES {fs::write(s.source.join(name),name)?;}
    Ok((Sample(root),s))
}

fn register(s:&Setup)->Result<()> {
    let config=format!("[plugins.\"{ID}\"]\nenabled = true\n[marketplaces.\"{MARKET}\"]\nsource_type = \"local\"\nsource = {}\n",
        json!(s.market()));
    replace(&s.codex.join("config.toml"),config.as_bytes())?;
    for (name,bytes) in s.plugin() {replace(&s.cache().join(s.version.to_string()).join(name),&bytes)?;}
    Ok(())
}

#[test]
fn install_cancel_reopen_repair_uninstall_reinstall()->Result<()> {
    let (root,mut s)=sample()?;
    let history=root.0.join("FileTimeMachineRecords/工程/exports");
    fs::create_dir_all(&history)?;
    fs::write(history.join("recording.json"),br#"{"enabled":true,"paused":["a"]}"#)?;
    fs::write(history.join("rounds.json"),b"[1,2,3]")?;
    let first=s.inspect()?;
    assert_eq!(first["action"],"install");
    assert_eq!(s.inspect()?,first);
    assert!(!s.base.exists() && !s.codex.exists());
    s.deploy(&first)?;
    assert!(s.deploy(&first).is_err());
    assert_eq!(s.inspect()?["action"],"connect");
    assert!(s.awaiting_confirmation()?);
    let link=s.link()?;
    assert_eq!(s.link()?,link);
    assert!(!s.codex.exists());
    assert!(link.starts_with("codex://plugins/file-time-machine?marketplacePath="));
    assert!(!link.contains(' ') && link.contains("%20"));
    register(&s)?;
    assert!(!s.awaiting_confirmation()?);
    fs::rename(&s.source,root.0.join("移走"))?;
    s.source=s.app();
    let cfg=s.codex.join("config.toml");
    let modified=cfg.metadata()?.modified()?;
    for _ in 0..2 {
        let status=s.inspect()?;
        assert_eq!(status["action"],"ready");
        assert_eq!(status["check_hooks"],true);
        assert_eq!(cfg.metadata()?.modified()?,modified);
    }
    let cache=s.cache().join(s.version.to_string());
    let bad=cache.join(".mcp.json");
    let original=fs::read(&bad)?;
    fs::write(&bad,br#"{"command":"other"}"#)?;
    assert!(s.inspect().is_err());
    assert!(s.deploy(&first).is_err());
    assert_eq!(fs::read(&bad)?,br#"{"command":"other"}"#);
    fs::write(&bad,&original)?;
    let extra=s.target().join("unknown");
    fs::write(&extra,"keep")?;
    assert!(s.inspect().is_err());
    fs::remove_file(extra)?;
    fs::write(&bad,b"{}")?;
    fs::remove_file(s.target().join("hooks/hooks.json"))?;
    let repair=s.inspect()?;
    assert_eq!(repair["action"],"repair");
    // Occupy the temporary index path to fail after publishing the staged source.
    let index=s.market().join(INDEX);
    let old=fs::read(&index)?;
    let busy=index.with_file_name(format!(".ftm-{}.tmp",std::process::id()));
    fs::write(&busy,"busy")?;
    assert!(s.deploy(&repair).is_err());
    assert_eq!(fs::read(&index)?,old);
    assert_eq!(fs::read(&bad)?,b"{}");
    assert!(!s.target().join("hooks/hooks.json").exists());
    fs::remove_file(busy)?;
    s.deploy(&repair)?;
    assert!(!bad.exists());
    register(&s)?;
    assert_eq!(s.inspect()?["action"],"ready");
    let other=root.0.join(".codex/plugins/cache/unrelated");
    fs::write(&other,b"keep")?;
    let mut market=s.index()?;
    let unrelated=json!({"name":"unrelated"});
    market["plugins"].as_array_mut().unwrap().push(unrelated.clone());
    fs::write(s.market().join(INDEX),market.to_string())?;
    fs::remove_dir_all(&cache)?;
    fs::remove_file(&cfg)?;
    // An occupied path must leave the uninstall entry usable for a retry.
    let busy=s.target().join("launcher.html");
    fs::remove_file(&busy)?;
    fs::create_dir(&busy)?;
    assert!(s.remove_files().is_err());
    assert_eq!(s.previous()?,Some(s.version.clone()));
    assert!(s.app().join(APP).is_file());
    fs::remove_dir(&busy)?;
    s.remove_files()?;
    assert!(!s.app().exists() && !s.target().exists());
    assert_eq!(s.index()?["plugins"],json!([unrelated]));
    assert_eq!(fs::read(other)?,b"keep");
    s.source=root.0.join("移走");
    assert_eq!(s.inspect()?["action"],"install");
    s.deploy(&s.inspect()?)?;
    register(&s)?;
    assert_eq!(s.inspect()?["action"],"ready");
    assert_eq!(fs::read(history.join("recording.json"))?,br#"{"enabled":true,"paused":["a"]}"#);
    assert_eq!(fs::read(history.join("rounds.json"))?,b"[1,2,3]");
    Ok(())
}

#[test]
fn upgrade_downgrade_disabled_and_unknown()->Result<()> {
    let (_root,mut s)=sample()?;
    s.version=Version::parse("2.0.0-win-preview.4")?;
    s.deploy(&s.inspect()?)?;
    register(&s)?;
    let old=s.version.clone();
    s.version=version();
    let upgrade=s.inspect()?;
    assert_eq!(upgrade["from"],old.to_string());
    assert_eq!(upgrade["action"],"upgrade");
    s.deploy(&upgrade)?;
    register(&s)?;
    assert_eq!(s.inspect()?["action"],"ready");
    s.version=old;
    assert_eq!(s.inspect().unwrap_err().to_string(),NEWER);
    s.version=version();
    let config=s.codex.join("config.toml");
    fs::write(&config,format!("[plugins.\"{ID}\"]\nenabled=false"))?;
    assert_eq!(s.inspect()?["action"],"disabled");
    fs::write(&config,"[invalid")?;
    assert!(s.inspect().is_err());
    assert_eq!(fs::read(&config)?,b"[invalid");
    #[cfg(unix)] {
        fs::remove_file(&config)?;
        std::os::unix::fs::symlink(s.market().join(INDEX),config)?;
        assert!(s.inspect().is_err());
    }
    Ok(())
}

#[test]
fn direct_install_does_not_need_market_registration()->Result<()> {
    let (_root,s)=sample()?;
    s.deploy(&s.inspect()?)?;
    register(&s)?;
    let config=s.codex.join("config.toml");
    let direct=format!("[plugins.\"{ID}\"]\nenabled = true\n");
    fs::write(&config,&direct)?;
    let ready=s.inspect()?;
    assert_eq!(ready["action"],"ready");
    assert_eq!(ready["check_hooks"],true);
    assert_eq!(fs::read_to_string(&config)?,direct);
    fs::write(&config,format!("{direct}[marketplaces.{MARKET}]\nsource_type = \"local\"\nsource = \"elsewhere\""))?;
    assert!(s.inspect().is_err());
    fs::write(&config,direct)?;
    fs::remove_file(s.cache().join(s.version.to_string()).join(".mcp.json"))?;
    assert_eq!(s.inspect()?["action"],"repair");
    fs::write(&config,"")?;
    assert_eq!(s.inspect()?["action"],"connect");
    Ok(())
}

#[test]
fn embedded_plugin_commands()->Result<()> {
    let (_root,s)=sample()?;
    let files=s.plugin();
    let mcp:Value=serde_json::from_slice(&files[".mcp.json"])?;
    let server=&mcp["mcpServers"]["history"];
    assert_eq!(server["command"],json!(s.app().join(APP)));
    assert_eq!(server["args"],json!(["--mcp"]));
    let rules:Value=serde_json::from_slice(&files["hooks/hooks.json"])?;
    assert_eq!(rules["hooks"].as_object().unwrap().len(),3);
    for event in ["UserPromptSubmit","Stop","Interrupt"] {
        let h=&rules["hooks"][event][0]["hooks"][0];
        assert_eq!(h["command"],h["commandWindows"]);
        assert!(h["command"].as_str().unwrap().contains("''目录"));
        assert!(h["command"].as_str().unwrap().ends_with("文件时光机.exe' --hook"));
    }
    assert!(std::str::from_utf8(&files["launcher.html"])?.contains(&s.version.to_string()));
    Ok(())
}

#[test]
#[ignore="requires an explicitly selected Codex CLI and isolated HOME"]
fn isolated_codex_registration()->Result<()> {
    let (root,s)=sample()?;
    s.deploy(&s.inspect()?)?;
    fs::create_dir(&s.codex)?;
    let run=|args:&[&str]|->Result<()>{
        let result=std::process::Command::new(env::var_os("FTM_TEST_CODEX_CLI").unwrap())
            .args(args).env_clear().env("HOME",&root.0).env("CODEX_HOME",&s.codex)
            .env("PATH","/usr/bin:/bin").current_dir(&root.0).output()?;
        assert!(result.status.success(),"{}",String::from_utf8_lossy(&result.stderr));
        Ok(())
    };
    run(&["plugin","marketplace","add",s.market().to_str().unwrap()])?;
    run(&["plugin","add",ID])?;
    assert_eq!(s.inspect()?["action"],"ready");
    run(&["plugin","remove",ID])?;
    run(&["plugin","marketplace","remove",MARKET])?;
    s.remove_files()?;
    assert!(!s.app().exists());
    Ok(())
}

fn ag_target(s:&Setup) -> PathBuf {s.home.join(".gemini/config/plugins/file-time-machine")}

#[test]
fn ag_alone_repair_upgrade_and_guardrails()->Result<()> {
    let (root,mut s)=sample()?;
    let target=ag_target(&s);
    let first=s.ag_state()?;
    assert_eq!(first["action"],"install");
    assert!(!target.parent().unwrap().exists() && !s.base.exists());
    s.change_ag(&first,false)?;
    assert_eq!(s.ag_state()?["action"],"ready");
    assert!(s.change_ag(&first,false).is_err());
    assert!(!s.codex.exists() && !s.market().exists());
    assert_eq!(s.inspect()?["action"],"install");
    let mcp=target.join("mcp_config.json");
    let bytes=fs::read(&mcp)?;
    let data:Value=serde_json::from_slice(&bytes)?;
    let exe=s.app().join(APP);
    assert_eq!(data["mcpServers"]["history"],json!({"command":exe,"args":["--antigravity-mcp"]}));
    let hooks=target.join("hooks.json");
    let original:Value=serde_json::from_slice(&fs::read(&hooks)?)?;
    assert_eq!(original[NAME].as_object().unwrap().len(),5);
    for event in ["SessionStart","PreInvocation","PostInvocation","Stop"]{
        let command=original[NAME][event][0]["command"].as_str().unwrap();
        assert!(command.contains("LOCALAPPDATA") && command.contains(&s.version.to_string()));
        assert!(command.contains(r"\文件时光机.exe') --hook --antigravity"));
        assert!(!command.contains("目录") && !command.contains("下载") && !command.contains("Applications/"));
    }
    assert!(target.join("assets/icon.png").is_file());
    assert!(target.join("skills/task-history/SKILL.md").is_file());
    assert!(launcher(&s.version).contains("tool-filter"));
    let modified=exe.metadata()?.modified()?;
    let original_manifest=target.join("plugin.json");
    let manifest_bytes=fs::read(&original_manifest)?;
    let mut manifest:Value=serde_json::from_slice(&manifest_bytes)?;
    fs::remove_file(&mcp)?;
    assert_eq!(s.ag_state()?["action"],"repair");
    s.change_ag(&s.ag_state()?,false)?;
    assert_eq!(fs::read(&mcp)?,bytes);
    assert_eq!(exe.metadata()?.modified()?,modified);
    fs::remove_file(&exe)?;
    assert_eq!(s.ag_state()?["action"],"repair");
    s.change_ag(&s.ag_state()?,false)?;
    assert!(exe.is_file());
    manifest["version"]=json!("2.1.0-preview.1");
    fs::write(&original_manifest,manifest.to_string())?;
    let mut off=original.clone();
    off[NAME]["enabled"]=json!(false);
    fs::write(&hooks,off.to_string())?;
    let disabled=s.ag_state()?;
    assert_eq!(disabled["action"],"disabled");
    assert!(s.change_ag(&disabled,false).is_err());
    assert_eq!(fs::read_to_string(&hooks)?,off.to_string());
    fs::write(&hooks,original.to_string())?;
    assert_eq!(s.ag_state()?["action"],"upgrade");
    s.change_ag(&s.ag_state()?,false)?;
    assert_eq!(fs::read(&original_manifest)?,manifest_bytes);
    manifest["version"]=json!("99.0.0");
    fs::write(&original_manifest,manifest.to_string())?;
    assert!(s.ag_state().unwrap_err().to_string().contains("降级"));
    fs::write(&original_manifest,&manifest_bytes)?;
    let cfg=s.codex.join("config.toml");
    replace(&cfg,b"broken[")?;
    assert_eq!(s.status(true,true)["hosts"][0]["state"]["action"],"notice");
    assert_eq!(s.status(true,true)["hosts"][1]["state"]["action"],"ready");
    fs::rename(&s.source,root.0.join("移走"))?;
    s.source=s.app();
    s.change_ag(&s.ag_state()?,true)?;
    assert!(!target.exists());
    assert_eq!(fs::read(cfg)?,b"broken[");
    fs::create_dir(&target)?;
    assert!(s.ag_state().unwrap_err().to_string().contains("同名"));
    fs::remove_dir(&target)?;
    #[cfg(unix)] {
        std::os::unix::fs::symlink(&root.0,&target)?;
        assert!(s.ag_state().is_err());
    }
    Ok(())
}

#[test]
fn both_clients_disconnect_and_reopen_preserves_history()->Result<()> {
    let (root,mut s)=sample()?;
    let history=root.0.join("FileTimeMachineRecords/样本/exports");
    fs::create_dir_all(&history)?;
    let saved=history.join("recording.json");
    let initial=br#"{"enabled":true,"paused":["abc"]}"#;
    fs::write(&saved,initial)?;
    let old=Version::parse("2.0.0-win-preview.7")?;
    s.version=old.clone();
    let label=format!("文件时光机\0{old}");
    fs::write(s.source.join(APP),b"MZ".iter().copied().chain(label.encode_utf16().flat_map(u16::to_le_bytes)).collect::<Vec<_>>())?;
    fs::write(s.source.join(FILES[2]),b"PK fixture")?;
    s.deploy(&s.inspect()?)?;
    register(&s)?;
    s.version=version();
    let before=s.status(true,true);
    let hosts=&before["hosts"];
    assert_eq!(hosts[0]["state"]["action"],"upgrade");
    assert_eq!(hosts[1]["state"]["action"],"install");
    let stale=json!({"host":"antigravity","state":hosts[1]["state"],"operation":"install"});
    assert!(connections::confirmed(&before,&stale).is_ok());
    s.deploy(&hosts[0]["state"])?;
    assert!(s.awaiting_confirmation()?);
    register(&s)?;
    let cfg=s.codex.join("config.toml");
    let config=fs::read(&cfg)?;
    s.change_ag(&hosts[1]["state"],false)?;
    assert_eq!(fs::read(&cfg)?,config);
    fs::rename(&s.source,root.0.join("移走"))?;
    s.source=s.app();
    for _ in 0..2 {
        let ready=s.status(true,true);
        assert!(connections::confirmed(&ready,&stale).is_err());
        for host in ready["hosts"].as_array().unwrap(){
            assert_eq!(host["state"]["action"],"ready");
            assert_ne!(host["evidence"]["live"],true);
            assert!(host["evidence"]["saved_at"].is_null());
        }
    }
    let current=s.version.clone();
    s.version=old;
    assert!(s.ag_state().is_err() && s.inspect().is_err());
    s.version=current;
    assert!(s.unlist().is_err());
    // A CLI can return before the plugin registration has actually gone.
    assert!(s.remove_files().is_err());
    assert_eq!(s.inspect()?["action"],"ready");
    assert_eq!(s.ag_state()?["action"],"ready");
    fs::remove_file(&cfg)?;
    assert!(s.remove_files().is_err());
    assert!(s.app().join(APP).is_file());
    s.unlist()?;
    assert_eq!(s.inspect()?["action"],"install");
    assert_eq!(s.ag_state()?["action"],"ready");
    s.change_ag(&s.ag_state()?,true)?;
    assert_eq!(s.ag_state()?["action"],"install");
    s.remove_files()?;
    assert!(!s.app().exists() && !ag_target(&s).exists());
    s.source=root.0.join("移走");
    s.change_ag(&s.ag_state()?,false)?;
    assert_eq!(s.ag_state()?["action"],"ready");
    assert_eq!(fs::read(saved)?,initial);
    Ok(())
}

#[test]
#[ignore="requires the official local Antigravity plugin validator"]
fn isolated_ag_validation()->Result<()> {
    let (root,s)=sample()?;
    s.change_ag(&s.ag_state()?,false)?;
    let report=std::process::Command::new(env::var_os("FTM_TEST_AGY").unwrap())
        .args(["plugin","validate","--strict","--json"]).arg(ag_target(&s))
        .env_clear().env("HOME",&root.0).env("PATH","/usr/bin:/bin").current_dir(&root.0).output()?;
    println!("{}",String::from_utf8_lossy(&report.stdout));
    assert!(report.status.success(),"{}",String::from_utf8_lossy(&report.stderr));
    Ok(())
}

#[test]
fn cleanup_selection_conflicts_and_shared_market()->Result<()> {
    let (root,s)=sample()?;
    s.deploy(&s.inspect()?)?;
    register(&s)?;
    s.change_ag(&s.ag_state()?,false)?;
    let p=s.profile();
    let untouched=root.0.join("手工备份");
    fs::write(&untouched,b"keep")?;
    let before=fs::read(s.codex.join("config.toml"))?;
    assert!(p.codex()?.connected());
    let hooks=ag_target(&s).join("hooks.json");
    let original=fs::read(&hooks)?;
    fs::write(&hooks,b"{}")?;
    assert!(p.ag().is_err() && p.codex()?.connected());
    fs::write(&hooks,original)?;
    let changed=s.target().join("hooks/hooks.json");
    let original=fs::read(&changed)?;
    fs::write(&changed,b"{\"external\":true}")?;
    assert!(p.sources().is_err());
    fs::write(&changed,original)?;
    let mut market=s.index()?;
    let other=json!({"name":"photos","source":{"source":"local","path":"./plugins/photos"}});
    market["plugins"].as_array_mut().unwrap().push(other.clone());
    fs::write(s.market().join(INDEX),market.to_string())?;
    let extra=s.market().join("plugins/photos/keep");
    replace(&extra,b"other plugin")?;
    p.ag()?.remove()?;
    assert!(p.ag()?.is_empty() && p.codex()?.connected());
    assert_eq!(fs::read(s.codex.join("config.toml"))?,before);
    // Simulated host has already removed its registration but left its cache.
    let cfg=s.codex.join("config.toml");
    let text=fs::read_to_string(&cfg)?.replace(ID,"photos@file-time-machine-local");
    fs::write(&cfg,&text)?;
    p.disconnect_codex(&p.codex()?)?;
    assert!(!p.codex()?.connected() && s.target().exists());
    let connection=s.base.join("connections/antigravity-1-2");
    replace(&connection.join("saved"),b"123")?;
    replace(&connection.join("notes"),b"keep")?;
    assert!(p.connections("antigravity").is_err());
    fs::remove_file(connection.join("notes"))?;
    p.connections("antigravity")?.remove()?;
    let stale=p.sources()?;
    market["plugins"][1]["name"]=json!("outside");
    fs::write(s.market().join(INDEX),market.to_string())?;
    assert!(p.clear_sources(&stale).is_err() && s.target().exists());
    market["plugins"][1]=other.clone();
    fs::write(s.market().join(INDEX),market.to_string())?;
    p.clear_sources(&p.sources()?)?;
    assert!(!s.target().exists() && !connection.exists() && s.app().is_dir());
    assert_eq!(fs::read_to_string(cfg)?,text);
    assert_eq!(fs::read(extra)?,b"other plugin");
    assert_eq!(s.index()?["plugins"],json!([other]));
    assert_eq!(fs::read(&untouched)?,b"keep");
    Ok(())
}

#[test]
fn reset_previous_connections_before_upgrading()->Result<()> {
    let (root,mut s)=sample()?;
    let history=root.0.join("FileTimeMachineRecords/工程/exports/recording.json");
    let saved=br#"{"enabled":true,"paused":["a"]}"#;
    replace(&history,saved)?;
    s.version=Version::parse("2.2.0-preview.3")?;
    s.deploy(&s.inspect()?)?;
    register(&s)?;
    s.change_ag(&s.ag_state()?,false)?;
    let old_app=s.app();
    s.version=version();
    let p=s.profile();
    assert!(p.codex()?.connected() && !p.ag()?.is_empty());
    // Simulate the host removing the registration, leaving its older files.
    fs::write(s.codex.join("config.toml"),b"")?;
    p.disconnect_codex(&p.codex()?)?;
    p.ag()?.remove()?;
    p.clear_sources(&p.sources()?)?;
    assert!(old_app.is_dir() && !p.codex()?.connected() && p.ag()?.is_empty());
    assert!(!s.market().exists() && !s.cache().exists());
    s.deploy(&s.inspect()?)?;
    register(&s)?;
    s.change_ag(&s.ag_state()?,false)?;
    assert_eq!(s.inspect()?["action"],"ready");
    assert_eq!(s.ag_state()?["action"],"ready");
    assert_eq!(fs::read(history)?,saved);
    Ok(())
}
