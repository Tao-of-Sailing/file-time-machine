"""Finder setup helpers for a disposable copy of the application."""
import json
import os
import shutil
from urllib.parse import unquote
from pathlib import Path
import subprocess


# This entry only exists in the temporary QA binary. Do not expose setup over MCP.
SETUP_PROBE = """
    if std::env::args().nth(1).as_deref() == Some("--qa-setup") {
        let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
        assert!(home.join(".qa-fixture").is_file());
        assert_eq!(std::env::var_os("CODEX_HOME").unwrap(), home.join(".codex").as_os_str());
        let command: Value = serde_json::from_reader(std::io::stdin()).unwrap();
        if command["test_cleanup"]==true {
            let mut state=cleanup::Session::default();
            let probe=||->Result<Value,String>{
                let plan=state.handle(&json!({"op":"cleanup_plan"}),||None)?;
                if command["mode"].is_null(){return Ok(plan)}
                let mut req=json!({"op":"cleanup_review","mode":command["mode"],"codex":command["codex"],
                    "antigravity":command["antigravity"],"confirm":command["confirm"]!=false,
                    "irreversible":command["irreversible"]!=false,"backup":command["backup"]==true});
                if command["skip_review"]!=true{ state.handle(&req,||None)?; }
                if command["cancel"]==true{return state.handle(&json!({"op":"cleanup_cancel"}),||None)}
                req["op"]=json!("cleanup_apply");
                state.handle(&req,||command["destination"].as_str().map(std::path::PathBuf::from))
            };
            println!("{}",serde_json::to_string(&{let mut probe=probe;probe()}).unwrap());
            return;
        }
        println!("{}", serde_json::to_string(&desktop::install(&command)).unwrap());
        return;
    }
"""


def intercept_setup(project):
    # The disposable executable uses two roots under HOME. Never launch the
    # real desktop client from an isolated profile, even on a failed test.
    src = project/'src/mac/connections.rs'
    body = src.read_text().split('fn open_codex(url:')[0]
    assert 'open_codex(&url)?' in body
    src.write_text(body + """
fn open_codex(url: &str) -> Result<(), String> {
    let home = PathBuf::from(env::var_os("HOME").unwrap());
    assert!(home.join(".qa-fixture").is_file());
    if home.join("fail-open").exists() { return Err("launch failed".into()); }
    std::fs::write(home.join("url"),url).unwrap();
    Ok(())
}
""")
    script = (project.parent/'integrations/mac_preview/install.zsh').read_text()
    assert '  /Applications/文件时光机.app)' in script
    script = script.replace('  /Applications/文件时光机.app)', '  "$HOME/system/Applications/文件时光机.app")')
    (project/'test-install.zsh').write_text(script)
    mac = project/'src/mac.rs'
    code = mac.read_text().replace('Path::new("/").join(BINARY)', 'home.join("system").join(BINARY)')
    mac.write_text(code.replace('../../integrations/mac_preview/install.zsh','../test-install.zsh'))


def check_connections(root, exe, archive):
    home = root / "连接 QA's 测试"
    codex = home / '.codex'
    codex.mkdir(parents=True)
    (home/'.qa-fixture').touch()
    env = dict(HOME=str(home), CODEX_HOME=str(codex), LANG='en_US.UTF-8',
               PATH='/usr/bin:/bin:/usr/sbin:/sbin')
    unpacked = root / '包'
    subprocess.run(['ditto', '-x', '-k', archive, unpacked], env=env, check=True)
    resources = unpacked/'文件时光机.app/Contents/Resources'
    subprocess.run(['sh', root/'reviewer/macos-app.sh', exe, home/'Applications', resources],
                   env=env, check=True)
    app = home/'Applications/文件时光机.app/Contents/MacOS/ftm-review'
    target = home/'.gemini/config/plugins/file-time-machine'
    history = home/'Library/Application Support/FileTimeMachineRecords'
    history.mkdir(parents=True)
    saved = history/'unchanged'
    saved.write_bytes(b'preserve')

    def run(mode, request=None):
        return json.loads(subprocess.check_output([app, mode], input=json.dumps(request),
                           text=True, cwd=root, env=env, timeout=40))

    def state(expected, host='antigravity'):
        snap = run('--connections')['hosts']
        assert [v['id'] for v in snap] == ['codex','antigravity']
        status = next(v['state'] for v in snap if v['id']==host)
        assert status['action']==expected, status
        return status

    def change(action, host='antigravity', operation=None):
        confirmed = dict(host=host, operation=operation or action, state=state(action, host))
        reply = run('--qa-setup', confirmed)
        assert 'Ok' in reply, reply
        assert saved.read_bytes()==b'preserve'
        return confirmed

    state('install','codex')
    state('install')
    assert not target.parent.exists() and not (codex/'config.toml').exists()
    market = home/'Library/Application Support/FileTimeMachinePlugin/marketplace'
    config_path = codex/'config.toml'
    index = market/'.agents/plugins/marketplace.json'
    cli = os.environ['FTM_TEST_CODEX_CLI']
    def accept():
        for args in [['marketplace','add',market],['add','file-time-machine@file-time-machine-local']]:
            subprocess.run([cli,'plugin',*args],env=env,check=True,cwd=root,timeout=20)

    def launch(action):
        (home/'url').unlink(missing_ok=True)
        change(action,'codex')
        assert unquote((home/'url').read_text()) == 'codex://plugins/file-time-machine?marketplacePath='+str(index)
        state('connect','codex')

    (home/'fail-open').touch()
    assert 'launch failed' in run('--qa-setup',dict(host='codex',operation='install',state=state('install','codex')))['Err']
    (home/'fail-open').unlink()
    state('connect','codex')
    before = index.stat().st_mtime_ns
    launch('connect')
    launch('connect')
    assert not config_path.exists() and before==index.stat().st_mtime_ns
    print('PASS 首装只准备资源，跳转失败、取消重试，未确认不注册')
    stale = change('install')
    state('ready')
    assert 'Err' in run('--qa-setup',stale)
    manifest, mcp, hooks = [target/f for f in ('plugin.json','mcp_config.json','hooks.json')]
    assert json.loads(mcp.read_bytes())['mcpServers']['history']==dict(command=str(app),args=['--antigravity-mcp'])
    group = json.loads(hooks.read_bytes())['file-time-machine']
    assert set(group)=={'enabled','SessionStart','PreInvocation','PostInvocation','Stop'}
    for name in set(group)-{'enabled'}:
        result = subprocess.check_output(['/bin/sh','-c',group[name][0]['command']],
                                         env=env, cwd=root, text=True, input='{}',timeout=8)
        assert json.loads(result)=={}
    assert not (codex/'config.toml').exists()
    accept()
    assert state('ready','codex')['check_hooks']
    config = (codex/'config.toml').read_bytes()
    original = {p: (p.stat().st_mtime_ns,p.read_bytes()) for p in target.rglob('*') if p.is_file()}
    state('ready')
    state('ready')
    assert all((p.stat().st_mtime_ns,p.read_bytes())==s for p,s in original.items())
    print('PASS 两端分开安装、含引号与空格的路径、状态变化拒绝、无信任写入、重复检查只读')
    mcp.unlink()
    mcp.symlink_to(saved)
    state('notice')
    mcp.unlink()
    change('repair')
    assert mcp.read_bytes()==original[mcp][1]
    mcp.write_text(json.dumps(json.loads(mcp.read_bytes()),indent=2))
    state('ready')
    data=json.loads(manifest.read_bytes())
    data['version']='99.0.0'
    manifest.write_text(json.dumps(data))
    assert '降级' in state('notice')['message']
    data['version']='1.0.0'
    manifest.write_text(json.dumps(data))
    hooks.write_text(json.dumps({'file-time-machine':dict(group,enabled=False)}))
    assert state('disabled')['version']=='1.0.0'
    hooks.write_bytes(original[hooks][1])
    change('upgrade')
    assert manifest.read_bytes()==original[manifest][1]
    hooks.write_text(json.dumps({'file-time-machine':dict(group,enabled=False)}))
    state('disabled')
    hooks.write_bytes(original[hooks][1])
    change('ready',operation='disconnect')
    state('install')
    assert not target.exists() and (codex/'config.toml').read_bytes()==config
    target.mkdir()
    assert '同名' in state('notice')['message']
    target.rmdir()
    target.symlink_to(root)
    state('notice')
    target.unlink()
    change('install')
    change('ready','codex','disconnect')
    launch('connect')
    state('ready')
    user = app
    system = home/'system/Applications/文件时光机.app/Contents/MacOS/ftm-review'
    shutil.copytree(user.parents[2],system.parents[2])
    version = state('connect','codex')['version']
    folder = market/'plugins'/('file-time-machine-'+version)
    def verify_commands(exe):
        server=json.loads((folder/'.mcp.json').read_bytes())['mcpServers']['history']
        assert server['command']==str(exe)
        hook=json.loads((folder/'hooks/hooks.json').read_bytes())['hooks']
        prefix='$HOME' if exe==user else ''
        assert len(hook)==3
        for item in hook.values():
            assert item[0]['hooks'][0]['command']==f'"{prefix}/Applications/文件时光机.app/Contents/MacOS/ftm-review" --hook'
    verify_commands(user)
    market_only=config_path.read_bytes()
    app=system
    both=run('--connections')
    assert both['application']==str(system.parents[2]) and both['other_application']==str(user.parents[2])
    assert state('repair','codex')['relocate']
    page=folder/'launcher.html'
    expected=page.read_bytes()
    page.write_bytes(expected+b'changed')
    state('notice','codex')
    page.write_bytes(expected)
    extra=folder/'unknown'
    extra.symlink_to(saved)
    state('notice','codex')
    extra.unlink()
    # Failure after staging must restore the previous installation.
    script=(root/'reviewer/test-install.zsh').read_text()
    assert '/bin/mv -- "$work/index.json" "$index"' in script
    fault=script.replace('/bin/mv -- "$work/index.json" "$index"','/usr/bin/false')
    initial=index.read_bytes()
    result=subprocess.run(['/bin/zsh','-f','-c',fault,'ftm-install','repair'],
                          env=env,cwd=system.parents[1]/'Resources',timeout=20)
    assert result.returncode!=0 and index.read_bytes()==initial
    verify_commands(user)
    # The previous release left its versioned source behind after removal.
    published={}
    previous_package=None
    for old_archive in filter(None,os.getenv('FTM_TEST_PREVIOUS_MAC','').split(os.pathsep)):
        from zipfile import ZipFile
        with ZipFile(old_archive) as z:
            source={file:z.read('文件时光机.app/Contents/Resources/plugin/'+file)
                    for file in ('launcher.html','skills/task-history/SKILL.md','.codex-plugin/plugin.json')}
            key=json.loads(source['.codex-plugin/plugin.json'])['version']
            published[key]=source
            if key=='2.2.0-preview.4':
                previous_package=Path(old_archive).resolve(strict=True)
    for old in ['2.1.0-preview.3','2.1.0-preview.4','2.2.0-preview.1','2.2.0-preview.2','2.2.0-preview.3','2.2.0-preview.4']:
        previous=folder.with_name('file-time-machine-'+old)
        if previous==folder: continue
        folder.rename(previous)
        originals={file:file.read_bytes() for file in [previous/'.codex-plugin/plugin.json',previous/'launcher.html',previous/'skills/task-history/SKILL.md']}
        for file,contents in originals.items():
            if old in published:
                contents=published[old][file.relative_to(previous).as_posix()]
            file.write_bytes(contents.replace(version.encode(),old.encode()))
        index.write_bytes(initial.replace(folder.name.encode(),previous.name.encode()))
        assert state('repair','codex')['from']==old
        app=user
        assert state('upgrade','codex')['from']==old
        app=system
        for file in [previous/'launcher.html',previous/'skills/task-history/SKILL.md']:
            correct=file.read_bytes()
            file.write_bytes(correct+b'changed')
            state('notice','codex')
            file.write_bytes(correct)
        for file,contents in originals.items():
            file.write_bytes(contents)
        previous.rename(folder)
        index.write_bytes(initial)
        print('Mac 旧安装源跨版本检测',old,'原包资源' if old in published else '合成样本',flush=True)
    launch('repair')
    verify_commands(system)
    assert config_path.read_bytes()==market_only
    assert list(market.parent.glob('.repair-*/registered/.mcp.json'))
    accept()
    state('ready','codex')
    app=user
    assert state('repair','codex')['relocate']
    launch('repair')
    verify_commands(user)
    assert list(market.parent.glob('.repair-*/cached/.mcp.json'))
    accept()
    state('ready','codex')
    state('ready')
    assert saved.read_bytes()==b'preserve'
    print('PASS 卸载留源、同位置重试、双向换位、备份回滚、内容及链接冲突保护、重新确认')
    index=home/'Library/Application Support/FileTimeMachinePlugin/marketplace/.agents/plugins/marketplace.json'
    data=json.loads(index.read_bytes())
    data['plugins'][0]['source']['path']='./plugins/file-time-machine-99.0.0'
    index.write_text(json.dumps(data))
    assert '降级' in state('notice','codex')['message']
    print('PASS 资源缺失修复、升级、防降级、用户停用、链接拒绝、同名保护、双端独立解除和重装')
    from uninstall import check as check_uninstall
    check_uninstall(root,exe,resources,previous_package)
    return resources.parent/'MacOS/ftm-review'
