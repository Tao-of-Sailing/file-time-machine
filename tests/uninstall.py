"""Isolated removal acceptance using the real Mac paths, CLI and signed test bundle.
The --qa-setup branch is compiled only in a throwaway QA copy, never in a ZIP.
"""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess as sp

NAME = 'file-time-machine'
MARKET = NAME + '-local'
PLUGIN = NAME + '@' + MARKET


def tree(root):
    return {p.relative_to(root).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in root.rglob('*') if not p.is_symlink() and p.is_file()}


def check(root, exe, resources, previous_package=None):
    home = root / '清理 验收'
    codex = home / '.codex'
    base = home / 'Library/Application Support/FileTimeMachinePlugin'
    records = base.parent / 'FileTimeMachineRecords'
    market = base / 'marketplace'
    cache = codex / 'plugins/cache' / MARKET / NAME
    ag = home / '.gemini/config/plugins' / NAME
    app = home / 'Applications/文件时光机.app'
    other = home / 'system/Applications/文件时光机.app'
    binary = app / 'Contents/MacOS/ftm-review'
    out = root / '我的手工备份'
    project = home / '工程 1'
    fixture = home / '.qa-fixture'
    codex.mkdir(parents=True)
    fixture.touch()
    out.mkdir()
    (out/'保留.md').write_bytes(b'keep')
    (project/'.git').mkdir(parents=True)
    (project/'.git/index').write_bytes(b'untouched')
    (project/'正文.txt').write_text('初始内容\r\n')
    env = dict(HOME=str(home), CODEX_HOME=str(codex), PATH='/usr/bin:/bin:/usr/sbin:/sbin', LANG='en_US.UTF-8')
    cli = os.environ['FTM_TEST_CODEX_CLI']
    config = codex/'config.toml'
    config.write_text('[plugins."other@elsewhere"]\nenabled = false\n')
    guards = [ag.parent/'unrelated/keep', codex/'plugins/cache/other/keep', base/'.repair-user/keep']
    for f in guards:
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_bytes(b'preserve')

    def run(*args, data=None):
        assert fixture.is_file() and root in home.parents and codex == home/'.codex'
        return sp.check_output(args, env=env, cwd=home, timeout=35,
                               input=json.dumps(data).encode() if data is not None else None)

    def add_app(template=resources):
        run('/bin/sh', root/'reviewer/macos-app.sh', exe, home/'Applications', template)

    def setup(cmd):
        return json.loads(run(binary, '--qa-setup', data=cmd))

    def cleanup(mode=None, *, error=None, **options):
        result = setup(dict(test_cleanup=True, mode=mode, **options))
        if error is not None:
            assert error in result.get('Err', ''), result
        else:
            assert 'Ok' in result, result
            return result['Ok']

    def connect():
        states = json.loads(run(binary, '--connections'))['hosts']
        for host in states:
            state = host['state']
            if state['action'] == 'ready':
                continue
            assert state['action'] in ('install', 'connect'), host
            result = setup(dict(host=host['id'], operation=state['action'], state=state))
            assert 'Ok' in result, result
            if host['id'] == 'codex':
                if '[marketplaces.' not in config.read_text():
                    run(cli, 'plugin', 'marketplace', 'add', market)
                run(cli, 'plugin', 'add', PLUGIN)
        assert all(v['state']['action']=='ready' for v in json.loads(run(binary,'--connections'))['hosts'])

    def hook(event='', action=None):
        data = dict(cwd=str(project), session_id='00000000-0000-4000-8000-000000000102',
                    turn_id='a', hook_event_name=event, prompt='修改正文', action=action)
        result = json.loads(run(binary, '--hook', *(['--recording'] if action else []), data=data))
        assert 'error' not in result, result

    add_app()
    connect()
    hook(action='enable')
    hook('UserPromptSubmit')
    cleanup('reset', error='任务')
    (project/'正文.txt').write_text('修改完成\n')
    hook('Stop')
    hook(action='pause')
    original, source = tree(records), tree(project)
    assert len(json.loads(next(records.glob('*/exports/rounds.json')).read_bytes())['rounds']) == 2
    saved_ag = tree(ag)
    saved_app = tree(app)
    saved_config = config.read_bytes()
    info = cleanup()
    assert info['codex'] and info['antigravity'] and info['history']['rounds'] == 2, info
    assert not info['other']
    assert info['history']['projects'] == 1
    cleanup('plugins', error='选择')
    cleanup('app', confirm=False, error='范围')
    cleanup('purge', irreversible=False, error='范围')
    cleanup('purge', skip_review=True, error='范围')
    cleanup('purge', backup=True, destination=str(project), error='工程')
    assert cleanup('purge', backup=True)['cancelled']
    assert cleanup('reset', cancel=True) is None
    preference = base/'ui-language.json'
    preference.write_bytes(b'unrecognized')
    cleanup('purge', backup=False, error='语言')
    assert preference.read_bytes()==b'unrecognized'
    preference.write_bytes(b'"en"')
    assert saved_config == config.read_bytes() and tree(app)==saved_app and tree(ag)==saved_ag
    assert tree(project)==source and tree(records)==original
    print('PASS 未完成任务、未选插件、取消、缺确认、导出取消及失败零删除',flush=True)

    session = next((base/'connections').glob('codex-*'))
    lease = session/'mcp/stdio'
    lease.parent.mkdir()
    with lease.open('wb') as lock:
        fcntl.flock(lock, fcntl.LOCK_SH)
        cleanup('reset',error='仍在连接')
        cleanup('plugins',antigravity=True)
        assert config.read_bytes()==saved_config and not ag.exists() and cache.exists()
    assert cleanup()['antigravity'] is False
    connect()
    cleanup('plugins',codex=True)
    assert not cleanup()['codex'] and tree(ag)==saved_ag
    assert list((market/'plugins').iterdir()) and session.exists() and not list(cache.glob('*'))
    assert tree(records)==original and tree(app)==saved_app
    print('PASS 两个单端分别解除、另一端保持，插件模式保留安装源与缓存回执',flush=True)
    connect()
    version = next(cache.iterdir()).name
    target = market/'plugins'/(NAME+'-'+version)
    bad = target/'launcher.html'
    data = bad.read_bytes()
    bad.unlink()
    bad.symlink_to(project/'正文.txt')
    cleanup('reset',error='链接')
    assert bad.is_symlink() and tree(project)==source
    bad.unlink()
    bad.write_bytes(data)
    marker = ag/'.file-time-machine'
    owner = marker.read_bytes()
    marker.write_bytes(b'other')
    cleanup('reset',error='来源')
    marker.write_bytes(owner)
    hooks = ag/'hooks.json'
    spec = hooks.read_bytes()
    hooks.write_bytes(spec.replace(b' --hook --antigravity',b'-other --hook --antigravity'))
    cleanup('reset',error='来源')
    hooks.write_bytes(spec)
    extra = ag/'手工备份'
    extra.write_bytes(b'safe')
    cleanup('reset',error='额外文件')
    assert tree(ag)['手工备份']==hashlib.sha256(b'safe').hexdigest()
    extra.unlink()
    with binary.open('rb'):
        cleanup('app',error='正在使用')
    # The app's contents may be writable while its parent is not.
    mode = app.parent.stat().st_mode
    try:
        app.parent.chmod(0o500)
        assert not os.access(app.parent, os.W_OK)
        cleanup('app',error='仍保留')
    finally:
        app.parent.chmod(mode)
    assert tree(records)==original and cache.exists() and tree(ag)==saved_ag and tree(app)==saved_app
    print('PASS 失配标记或钩子、同名附加文件、链接、应用占用、父目录只读阻断',flush=True)
    stale = market/'plugins'/(NAME+'-2.2.0-preview.1')
    shutil.copytree(target,stale)
    manifest = stale/'.codex-plugin/plugin.json'
    manifest.write_bytes(manifest.read_bytes().replace(version.encode(),b'2.2.0-preview.1'))
    launcher = stale/'launcher.html'
    launcher.write_bytes(launcher.read_bytes().replace(version.encode(),b'2.2.0-preview.1'))
    cleanup('reset')
    assert app.exists() and not ag.exists() and not market.exists() and not cache.exists()
    assert not (base/'connections').exists() and tree(records)==original
    assert MARKET not in config.read_text()
    assert preference.read_bytes()==b'"en"'
    assert all(row['state']['action']=='install' for row in json.loads(run(binary,'--connections'))['hosts'])
    connect()
    assert tree(records)==original and tree(ag)==saved_ag
    cleanup('plugins',codex=True,antigravity=True)
    assert not cleanup()['codex'] and not ag.exists() and tree(records)==original
    connect()
    print('PASS 旧源与连接缓存移除、重置后重连、同时卸载两个插件',flush=True)

    shutil.copytree(app,other)
    assert Path(cleanup()['other'])==other
    assert cleanup('app')['removed']
    assert not app.exists() and tree(other)==saved_app and not ag.exists() and not market.exists()
    assert tree(records)==original and tree(project)==source
    assert preference.read_bytes()==b'"en"'
    add_app()
    connect()
    assert tree(records)==original
    assert cleanup()['history']['rounds']==2
    print('PASS 临时固定应用自卸载、保留另一副本，重装后历史与记录开关、暂停逐字节一致',flush=True)
    before = tree(out)
    reply = cleanup('purge',backup=True,destination=str(out))
    backup = Path(reply['backup'])
    assert reply['purged'] and reply['removed'] and not app.exists() and not ag.exists()
    assert not preference.exists()
    assert backup.parent==out and tree(backup)==original
    assert all(tree(out)[f]==h for f,h in before.items())
    assert not tree(records) and tree(other)==saved_app and tree(project)==source
    assert 'other@elsewhere' in config.read_text() and all(f.read_bytes()==b'preserve' for f in guards)
    print('PASS 彻底卸载先备份，源工程与 Git、手工备份、其他插件和配置保持不变',flush=True)
    add_app()
    connect()
    hook(action='enable')
    assert cleanup()['history']['projects']==1
    preserved = tree(out)
    assert cleanup('purge',backup=False)==dict(purged=True,removed=True,backup=None)
    assert not tree(records) and not app.exists() and not ag.exists() and not market.exists()
    assert tree(out)==preserved and tree(project)==source and tree(other)==saved_app
    assert all(f.read_bytes()==b'preserve' for f in guards)
    print('PASS 明确不导出后清除新样本，先前的备份、源工程及其他副本保持原样',flush=True)
    if previous_package:
        # Replace only the test application. Leave both older host registrations intact.
        run('/usr/bin/ditto','-x','-k',previous_package,root/'旧包')
        add_app(root/'旧包/文件时光机.app/Contents/Resources')
        connect()
        hook(action='enable')
        hook(action='pause')
        prior=tree(records)
        assert (cache/'2.2.0-preview.4').is_dir()
        assert json.loads((ag/'plugin.json').read_bytes())['version']=='2.2.0-preview.4'
        app.rename(home/'暂存旧应用')
        add_app()
        menu=cleanup()
        assert menu['codex'] and menu['antigravity'] and not any(menu['issues'].values()),menu
        cleanup('reset')
        assert not market.exists() and not cache.exists() and not ag.exists()
        assert app.exists() and not (base/'connections').exists() and tree(records)==prior
        connect()
        assert tree(records)==prior and tree(out)==preserved and tree(project)==source
        print('PASS 仅替换临时应用，未先升级两端 preview.3 插件，直接重置并重新接入，保留历史和暂停',flush=True)
