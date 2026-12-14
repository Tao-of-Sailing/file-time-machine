"""Real Rust stdio server, disposable home. No desktop user accounts or messages."""
import hashlib
import json
import os
from pathlib import Path
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import uuid

ROOT = Path(__file__).resolve().parents[1]
AG = 'antigravity.google/conversation_id'
CHAT, OTHER = str(uuid.uuid4()), str(uuid.uuid4())


class Panel:
    def __init__(self, exe, env, cwd, ag=False):
        self.proc = subprocess.Popen([exe, '--antigravity-mcp' if ag else '--mcp'], env=env,
                                     cwd=cwd, stdin=-1, stdout=-1, bufsize=0)
        self.key = AG if ag else 'threadId'

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.proc.stdin.close()
        try:
            assert self.proc.wait(timeout=4) == 0
        finally:
            if self.proc.poll() is None:
                self.proc.kill()
                self.proc.wait()
            self.proc.stdout.close()

    def send(self, **data):
        self.proc.stdin.write((json.dumps(dict(jsonrpc='2.0', **data))+'\n').encode())

    def read(self, timeout=4):
        assert select.select([self.proc.stdout], [], [], timeout)[0], 'MCP 未及时应答'
        return json.loads(self.proc.stdout.readline())

    def init(self, roots=False):
        self.send(id=1, method='initialize', params={'capabilities': {'roots': {}} if roots else {}})
        assert 'result' in self.read()
        self.send(method='notifications/initialized')

    def request(self, cid=CHAT, tool='current_rounds', **args):
        self.send(id=2, method='tools/call', params=dict(name=tool, arguments=args,
                  _meta={} if cid is None else {self.key: cid}))

    def result(self, error=False, timeout=4):
        msg = self.read(timeout)
        assert msg.get('id') == 2, msg
        r = msg['result']
        text = r['content'][0]['text']
        assert bool(r.get('isError')) == error, text
        return text if error else json.loads(text)

    def call(self, *args, error=False, **kw):
        self.request(*args, **kw)
        return self.result(error)

    def query(self):
        msg = self.read()
        assert msg.get('method') == 'roots/list', msg
        return msg['id']

    def roots(self, token, *paths):
        self.send(id=token, result={'roots': [{'uri': p.as_uri()} for p in paths]})

    def open_saved(self, exe, store, row):
        self.request(CHAT, 'open_round', round_id=row['id'], path='正文.txt')
        try:
            assert self.result(timeout=14)=={'opened':True,'window_ready':True}
        finally:
            # Only close the child of this disposable MCP process, by exact executable.
            children = subprocess.run(['/usr/bin/pgrep','-P',str(self.proc.pid)],stdout=-1,text=True)
            pid, = children.stdout.split()
            cmd = subprocess.check_output(['/bin/ps','-ww','-p',pid,'-o','command='],text=True).strip()
            assert cmd.startswith(str(exe)+' --native ')
            os.kill(int(pid), signal.SIGTERM)
        assert cmd==f"{exe} --native --history {store} --round {row['id']} --path 正文.txt"


def fingerprint(*dirs):
    return {p: (p.stat().st_mtime_ns, hashlib.sha256(p.read_bytes()).hexdigest())
            for d in dirs for p in d.rglob('*') if p.is_file()}


def test(base, binary):
    home = base/'临时 用户'
    support = home/'Library/Application Support'
    records = support/'FileTimeMachineRecords'
    config = home/'.codex'
    left, right = (base/n/'同名 工程' for n in ('甲', '乙'))
    older = base/'早已存在的另一个目录'
    older.mkdir()
    exe = home/'Applications/文件时光机.app/Contents/MacOS/ftm-review'
    plugin = exe.parents[1]/'Resources/plugin'
    for path in (support, config, left, right):
        path.mkdir(parents=True)
    env = dict(HOME=str(home), CFFIXED_USER_HOME=str(home), CODEX_HOME=str(config), LANG='en_US.UTF-8', PATH='/usr/bin:/bin')
    if binary.suffix == '.zip':
        subprocess.run(['/usr/bin/ditto','-x','-k',binary,home/'Applications'],check=True,env=env)
    else:
        exe.parent.mkdir(parents=True)
        plugin.mkdir(parents=True)
        shutil.copy2(binary, exe)
        for name in ('launcher.html', 'plugin.json'):
            shutil.copy2(ROOT/'integrations/file-time-machine'/name, plugin/name)

    # No project identity, conversation, storage or model required.
    # Verify fresh OS-locale auto-detection (en_US -> en, zh_CN -> zh-CN) before any saved preference.
    pref = support/'FileTimeMachinePlugin/ui-language.json'
    with Panel(exe,env,plugin) as codex_en, Panel(exe,env,plugin,True) as ag_en:
        codex_en.init()
        ag_en.init()
        assert codex_en.call(None)['ui_language'] == ag_en.call(None)['ui_language'] == 'en'
        assert not pref.exists()
    env_zh = dict(env, LANG='zh_CN.UTF-8', LC_ALL='zh_CN.UTF-8')
    with Panel(exe,env_zh,plugin) as codex, Panel(exe,env_zh,plugin,True) as ag:
        codex.init()
        ag.init()
        assert codex.call(None)['ui_language'] == ag.call(None)['ui_language'] == 'zh-CN'
        assert not pref.exists()
        assert codex.call(None,'set_ui_language',language='en') == {'ui_language':'en'}
        assert ag.call(None)['ui_language']=='en'
        ag.call(None,'set_ui_language',language='../en',error=True)
        assert codex.call(None)['ui_language']=='en'
        assert ag.call(None,'set_ui_language',language='zh-CN')['ui_language']=='zh-CN'
        assert codex.call(None)['ui_language']=='zh-CN'
        pref.unlink()
        marker = base/'untouched'
        marker.write_bytes(b'"en"')
        pref.symlink_to(marker)
        assert codex.call(None)['ui_language']=='zh-CN'
        codex.call(None,'set_ui_language',language='zh-CN',error=True)
        assert marker.read_bytes()==b'"en"' and pref.is_symlink()
        pref.unlink()
        pref.write_bytes(b'other')
        ag.call(None,'set_ui_language',language='en',error=True)
        assert pref.read_bytes()==b'other'
        pref.unlink()
        assert not list(records.glob('*/exports/rounds.json'))

    def hook(kind, project=left):
        event = dict(conversationId=CHAT, workspacePaths=[str(project)], cwd=str(project),
                     transcriptPath=str(home/'.gemini/antigravity/brain'/CHAT/'log'),
                     hookEventName=kind, invocationNum=0, initialNumSteps=2, fullyIdle=True,
                     lastUserInput='修改观测', terminationReason='NO_TOOL_CALL')
        subprocess.run([exe,'--hook','--antigravity'], cwd=plugin, env=env,
                       input=json.dumps(event).encode(), stdout=-1, timeout=5, check=True)

    for project, cid in [(left, CHAT), (right, OTHER)]:
        (project/'正文.txt').write_text('起点')
        with Panel(exe, env, project) as c:
            c.call(cid, 'recording', action='enable')
    hook('PreInvocation')
    (left/'正文.txt').write_text('新版本')
    hook('Stop')
    with Panel(exe, env, plugin, True) as c:
        current = c.call()
        assert not current.get('awaiting_session') and len(current['rounds']) == 2
        assert c.call(OTHER)['waiting_for_project']  # Codex UUID must not match AG.
    with Panel(exe, env, right) as c:
        other = c.call(OTHER)
    assert other['project_id'] != current['project_id']
    before = fingerprint(left,right,records)
    binding = next((support/'FileTimeMachinePlugin/connections').glob('antigravity-*/'+hashlib.sha256(uuid.UUID(CHAT).bytes).hexdigest()))
    saved = json.loads(binding.read_bytes())
    binding.write_text(json.dumps(dict(saved,updated=0)))
    with Panel(exe, env, plugin, True) as c:
        assert c.call()['historical_session']
        assert c.call(CHAT,'recording',action='disable',error=True)
    binding.write_text(json.dumps(dict(saved,updated=0,blocked=True)))
    with Panel(exe, env, plugin, True) as c:
        assert c.call(error=True)
    binding.unlink()
    for ag in (True, False):
        with Panel(exe, env, plugin if ag else config, ag) as c:
            c.init(roots=ag)  # Even an advertised global list is not an AG conversation.
            for cid in (None, CHAT[:6], str(uuid.uuid4()), 'antigravity:'+CHAT):
                assert c.call(cid,refresh=True)['waiting_for_project']
            view = c.call(refresh=True)
            assert view['rounds'] == current['rounds'] and view['project_id'] == current['project_id']
            assert view['awaiting_session'] and view['historical_session'] and not view.get('confirmed_round')
            if binary.suffix == '.zip':
                c.open_saved(exe, records/view['project_id'], view['rounds'][-1])
                print('实窗首帧及工程、轮次、文件通过',c.key,flush=True)
            assert c.call(CHAT,'recording',action='disable',error=True)
            assert c.call(CHAT,'rename_round',round_id=current['rounds'][-1]['id'],name='拒绝',
                          previous='',context=view['project_id']+':',error=True)
            if not ag:
                assert c.call(OTHER)['project_id'] == other['project_id']
            assert c.call()['rounds'] == view['rounds']
    assert fingerprint(left,right,records) == before
    print('旧会话通过　过期和重装后按来源与完整 ID 唯一回读，只读操作，不改历史或工程')

    with Panel(exe, env, home) as c:
        c.init(roots=True)
        first = c.query()
        c.roots(first)
        assert c.call(None)['waiting_for_project']
        assert c.call()['historical_session']
        assert c.call(CHAT,'recording',action='disable',error=True)
        c.request(None,refresh=True)
        slow = c.query()
        assert c.result()['checking_roots']
        # Switching panes may only send tool-input, without roots/list_changed.
        c.request(None,refresh=True)
        switched = c.query()
        assert switched != slow and c.result()['checking_roots']
        c.roots(slow, right)
        assert c.call(None)['checking_roots']
        c.send(method='notifications/roots/list_changed')
        latest = c.query()
        c.roots(switched, right)
        assert c.call(None)['waiting_for_project']
        c.roots(latest,left)
        assert c.call(None)['rounds'] == current['rounds']
        assert c.call(None,'recording',action='pause',error=True)
        for paths in [(right,), (left,right), (left,)]:
            c.request(None,refresh=True)
            token = c.query()
            assert c.result()['checking_roots']
            c.roots(token,*paths)
            result=c.call(None)
            if len(paths)==2:
                assert result['waiting_for_project'] and c.call()['waiting_for_project']
            else:
                assert result['project_id']==(other if paths[0]==right else current)['project_id']
        left.rename(base/'移出')
        left.mkdir()
        assert c.call(None,error=True)
        c.request(None,refresh=True)
        token=c.query()
        assert c.result()['checking_roots']
        c.roots(token,left)
        assert c.call(None).get('waiting_for_project')
        left.rmdir()
        older.rename(left)
        c.request(None,refresh=True)
        token=c.query()
        assert c.result()['checking_roots']
        c.roots(token,right)
        assert c.call(None)['project_id']==other['project_id']
        c.send(method='notifications/roots/list_changed')
        c.roots(c.query(),left)
        assert c.call(None).get('waiting_for_project')
        left.rename(older)
        (base/'移出').rename(left)
    with Panel(exe, env, left) as c:
        c.init(roots=True)
        c.roots(c.query(),right)
        assert c.call()['waiting_for_project']
    with Panel(exe, env, config) as c:
        c.init(roots=True)
        assert c.call(None,refresh=True)['waiting_for_project']
        assert c.call(OTHER,refresh=True)['historical_session']
    assert fingerprint(left,right,records)==before
    print('新会话通过　迟到目录、主动复查、乱序、多根、替换、同名切换、前序一致且不增轮')

    with Panel(exe, env, plugin, True) as c:
        assert c.call()['historical_session']
        left.rename(base/'移出')
        left.mkdir()
        assert c.call()['waiting_for_project']
        left.rmdir()
        left.symlink_to(right)
        assert c.call()['waiting_for_project']
        left.unlink()
        older.rename(left)
        assert '已被替换' in c.call(error=True)
        left.rename(older)
        (base/'移出').rename(left)
        assert c.call()['historical_session']
        index = records/other['project_id']/'exports/rounds.json'
        contents=index.read_bytes()
        data=json.loads(contents)
        data['rounds'][0]['session_id']='antigravity:'+CHAT
        index.write_text(json.dumps(data))
        assert c.call()['waiting_for_project']
        index.write_bytes(contents)
        assert c.call()['historical_session']
        hook('SessionStart')
        assert not c.call().get('awaiting_session')
        hook('SessionStart',right)
        assert c.call(error=True)
    print('歧义保护通过　历史冲突、目录替换和链接拒绝，迟到事件自动恢复，后续冲突不回退')


if __name__=='__main__':
    with tempfile.TemporaryDirectory(prefix='ftm-context-') as temp:
        test(Path(temp).resolve(),Path(sys.argv[1]).resolve(strict=True))
