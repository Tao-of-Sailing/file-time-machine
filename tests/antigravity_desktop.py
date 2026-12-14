"""Isolated transport and lifecycle checks. This is separate from the real App trial."""
import hashlib
import json
from pathlib import Path
import os
import shutil
import subprocess
import tempfile
import sys
import uuid

ROOT = Path(__file__).resolve().parents[1]
A, B = str(uuid.uuid4()), str(uuid.uuid4())
META = 'antigravity.google/conversation_id'


def check(area, binary):
    home, project = area / '用户 甲', area / '工程 甲'
    support = home / 'Library/Application Support'
    support.mkdir(parents=True)
    project.mkdir()
    other = area / '子目录' / project.name
    other.mkdir(parents=True)
    exe = home/'Applications/文件时光机.app/Contents/MacOS/ftm-review'
    exe.parent.mkdir(parents=True)
    shutil.copy2(binary, exe)
    resources = exe.parents[1]/'Resources/plugin'
    resources.mkdir(parents=True)
    for name in ('launcher.html', 'plugin.json'):
        shutil.copy2(ROOT / 'integrations/file-time-machine' / name, resources/name)
    env = dict(HOME=str(home), PATH='/usr/bin:/bin', LANG='en_US.UTF-8')

    def run(*args, data):
        return json.loads(subprocess.check_output([exe, *args], cwd=project if '--mcp' in args else resources,
                          input=json.dumps(data)+'\n', env=env, text=True, timeout=15))

    def rpc(method, codex=False, **params):
        return run('--mcp' if codex else '--antigravity-mcp',
                   data=dict(id=1, jsonrpc='2.0', method=method, params=params))['result']

    def call(operation='current_rounds', cid=A, codex=False, error=False, **args):
        meta = {('threadId' if codex else META): cid}
        response = rpc('tools/call', codex, name=operation, _meta=meta, arguments=args)
        text = response['content'][0]['text']
        assert bool(response.get('isError')) == error, text
        return text if error else json.loads(text)

    def hook(event, cid=A, pilot=False, **values):
        data = dict(conversationId=cid, workspacePaths=[str(project)], cwd=str(project),
                    transcriptPath=str(home/'.gemini/antigravity/brain'/cid/'.system_generated/logs/transcript.jsonl'),
                    hookEventName=event, lastUserInput='校订观测。后文不应持久化', invocationNum=0,
                    fullyIdle=True, terminationReason='NO_TOOL_CALL')
        data.update(values)
        scope = ['--pilot', str(project)] if pilot else []
        response = run('--hook', '--antigravity', *scope, data=data)
        assert response == ({'decision':'allow'} if event == 'Stop' else {})

    def pre(step, **kw):
        hook('PreInvocation', initialNumSteps=step, **kw)

    def codex(kind, turn):
        assert run('--hook',data=dict(cwd=str(project), session_id=A, turn_id=turn,
                   hook_event_name=kind, prompt='Codex 写入初稿')) == {}

    def evidence(host='antigravity'):
        return next(h['evidence'] for h in run('--connections', data={})['hosts'] if h['id']==host)

    def connect(proc, method):
        proc.stdin.write(json.dumps(dict(jsonrpc='2.0',method=method,id=1))+'\n')
        proc.stdin.flush()
        assert 'result' in json.loads(proc.stdout.readline())

    for root, pilot in ((home,False), (support/'FileTimeMachinePlugin',False), (other,True)):
        hook('SessionStart', cwd=str(root), workspacePaths=[str(root)], pilot=pilot)
        assert not list(support.iterdir())
    assert not evidence().get('live')
    client = dict(stdin=subprocess.PIPE,stdout=subprocess.PIPE,env=env,cwd=resources,text=True)
    with subprocess.Popen([exe,'--antigravity-mcp'],**client) as first, \
         subprocess.Popen([exe,'--antigravity-mcp'],**client) as second:
        for proc in (first, second):
            connect(proc,'initialize')
            if proc is first:
                assert not evidence().get('live')
            proc.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
            connect(proc,'ping')
            assert evidence()['live'] and not evidence('codex').get('live')
        first.stdin.close()
        assert first.wait(timeout=5)==0 and evidence()['live']
        second.kill()
        second.wait(timeout=5)
    assert not evidence()['live'] and not evidence()['saved_at']
    print('连接状态通过　握手前未连接、并行客户端、正常退出、意外退出与跨端隔离')

    tools = rpc('tools/list')['tools']
    assert [t['name'] for t in tools] == ['launcher','set_ui_language','current_rounds','browse_history','open_round','open_chat','rename_round','recording']
    entry = tools[0]['_meta']
    assert entry['com.google.antigravity/ui']['entrypoints'] == [{'type':'aux_pane','title':'文件时光机'}]
    assert 'openai/ui' not in entry
    assert rpc('tools/call', name='launcher', arguments={})['content']
    assert 'tool-filter' in rpc('resources/read', uri=entry['ui']['resourceUri'])['contents'][0]['text']
    assert call()['waiting_for_project']
    assert call('recording', action='enable', project=str(project), error=True)
    assert call('recording', action='enable', error=True)
    assert not (support/'FileTimeMachineRecords').exists()
    for surface in ('antigravity-cli','antigravity-ide'):
        hook('SessionStart', transcriptPath=str(home/'.gemini'/surface/'brain'/A/'transcript.jsonl'))
        assert call()['waiting_for_project']
    hook('SessionStart', transcriptPath=str(home/'.gemini/antigravity/brain'/A/'..'/B/'transcript.jsonl'))
    assert call()['waiting_for_project']
    hook('SessionStart')
    assert call()['project'] == project.name
    assert evidence()['hook_at'] and not evidence()['saved_at']
    assert call(cid=B)['waiting_for_project']
    for bad in ([str(project),str(other)], [], [str(other)]):
        hook('PreInvocation', initialNumSteps=1, workspacePaths=bad)
        assert call(error=True)
        assert call('recording', action='enable', error=True)
        assert not (support/'FileTimeMachineRecords').exists()
    link = area / '链接'
    link.symlink_to(project)
    hook('SessionStart', cwd=str(link), workspacePaths=[str(link)])
    assert call(error=True)
    hook('SessionStart')
    project.rename(area/'原目录')
    project.mkdir()
    assert call(error=True)
    hook('PostInvocation')
    assert call('recording', action='enable', error=True)
    project.rmdir()
    (area/'原目录').rename(project)
    hook('SessionStart')
    assert call()['project_id'] == call(codex=True)['project_id']
    hook('SessionStart', cid=B, cwd=str(other), workspacePaths=[str(other)])
    assert call(cid=B)['project_id'] != call()['project_id']
    for roots, pilot in (([home, project], False), ([other], False), ([other], True)):
        hook('PostInvocation', cwd=str(roots[0]), workspacePaths=list(map(str, roots)), pilot=pilot)
        assert call(error=True)
        assert call('recording', action='enable', error=True)
        assert not (support/'FileTimeMachineRecords').exists()
        hook('SessionStart')
        assert call()['project_id'] == call(codex=True)['project_id']
    print('原生接口通过　空参、真实标识关联、错误路径、多根隔离、符号链接、同名和换目录保护')
    path = project/'观测.txt'
    path.write_bytes(b'V0\r\n')
    call('recording', codex=True, action='enable')
    early = call(codex=True,cid=None)
    assert early['awaiting_session'] and early['enabled'] and len(early['rounds'])==1
    assert call('recording',codex=True,cid=None,action='disable',error=True)
    assert call(codex=True)['rounds']==early['rounds'] and not call(codex=True).get('awaiting_session')
    stale = early['project_id']+':'+A
    assert call('recording',action='disable',context=stale,error=True)
    assert call('recording',action='disable',cid=B,codex=True,context=stale,error=True)
    assert call('recording',action='status',codex=True,context=stale)['enabled']
    assert call(cid=None)['waiting_for_project']
    # Simulate a host that implements MCP roots; no first chat or model-supplied path.
    for cwd in (project,home):
        with subprocess.Popen([exe,'--mcp'],**dict(client,cwd=cwd)) as proc:
            def send(**req):
                print(json.dumps(dict(jsonrpc='2.0',**req)),file=proc.stdin,flush=True)
            def receive():
                import select
                assert select.select([proc.stdout],[],[],5)[0]
                return json.loads(proc.stdout.readline())
            def read_panel():
                send(method='tools/call', id=2, params=dict(name='current_rounds',arguments={}))
                return json.loads(receive()['result']['content'][0]['text'])
            send(method='initialize',id=1,params={'capabilities':{'roots':{'listChanged':True}}})
            assert 'result' in receive()
            for i,uris in enumerate([[project.as_uri()],[],[project.as_uri(),other.as_uri()],
                                   [link.as_uri()],['file://wrong.host/tmp'],['file:///'],
                                   [home.as_uri()],[project.as_uri()+'/../xx'],[project.as_uri()]]):
                send(method='notifications/initialized' if i==0 else 'notifications/roots/list_changed')
                req=receive()
                assert req['method']=='roots/list' and read_panel()['waiting_for_project']
                result=dict(roots=[dict(uri=uri) for uri in uris])
                send(id=req['id'],result=result)
                panel=read_panel()
                if uris==[project.as_uri()]:
                    assert panel['rounds']==early['rounds'] and panel['awaiting_session']
                else:
                    assert panel['waiting_for_project'],panel
            proc.stdin.close()
            assert proc.wait(timeout=5)==0
    print('首条消息前　可信目录可读、无身份禁改、按能力协商目录、切换和多根保护通过')
    assert 'Antigravity' in call()['warning'] and 'Codex' in call(codex=True)['warning']
    status = call('recording', action='status')
    assert set(status)=={'project','enabled','paused','awaiting_end','warning'} and status['enabled']
    codex('UserPromptSubmit','a')
    path.write_bytes(b'V1\r\n')
    codex('Stop','a')
    rows = call()['rounds']
    assert len(rows)==2 and rows[-1]['tool']=='codex'
    before = rows[-1]['checkpoint']
    pre(1)
    pre(1)
    path.write_bytes(b'V2\r\n')
    hook('PostInvocation')
    pre(2,invocationNum=1)
    hook('Stop',fullyIdle=False)
    assert call()['rounds']==rows and not evidence()['saved_at'] and evidence('codex')['saved_at']
    pre(3)
    path.write_bytes(b'V3\r\n')
    hook('Stop')
    hook('Stop')
    pre(1)
    hook('Stop')
    rows = call(codex=True)['rounds']
    assert len(rows)==3 and rows[-1]['before']==before
    assert rows[-1]['tool']=='antigravity' and rows[-1]['name']=='校订观测'
    assert call()['confirmed_round']==3 and call(codex=True)['confirmed_round']==2
    assert evidence()['saved_at'] and not evidence()['live']
    review = call('review',codex=True,project=str(project),round_id=rows[-1]['id'],path=path.name)
    assert '-V1' in review['diff'] and '+V3' in review['diff'], review
    cross_round = rows[-1]['id']
    assert not call(cid=B)['rounds']
    print('跨端连续读取通过　多次调用、后台延迟、重复 Stop、旧事件重试、原文与正确前序')
    pre(7)
    hook('Stop')
    pre(9)
    path.write_text('撤销')
    path.write_bytes(b'V3\r\n')
    hook('Stop')
    assert len(call()['rounds'])==3
    call('recording', action='pause')
    assert not call(codex=True)['paused']
    pre(12)
    path.write_text('暂停')
    hook('Stop')
    call('recording', action='resume')
    pre(15)
    hook('Stop')
    assert len(call()['rounds'])==3
    pre(18)
    path.write_text('取消')
    pre(22)
    assert call()['rounds'][-1]['status']=='incomplete'
    hook('Stop')
    for n,reason in enumerate(['USER_CANCELED','ERROR']):
        pre(26+n, lastUserInput='password=never-save')
        path.write_text(reason)
        hook('Stop', terminationReason=reason)
        hook('Stop')
        assert call()['rounds'][-1]['status']=='interrupted'
    assert len(call()['rounds'])==6
    print('异常处理通过　纯讨论、撤销、单聊暂停恢复、缺失 Stop、取消、错误和重试')
    pre(32)
    codex('UserPromptSubmit','concurrent')
    path.write_text('双方重叠')
    hook('Stop')
    codex('Stop','concurrent')
    rows = call()['rounds']
    assert len(rows)==7 and rows[-1]['status']=='overlap' and '归属未知' in rows[-1]['note'], rows[-2:]
    pre(33)
    new = project/'临时.txt'
    new.write_text('新增')
    hook('Stop')
    pre(34)
    assert call()['rounds'][-1]['before']==rows[-1]['checkpoint']
    renamed = project/'移入.txt'
    new.rename(renamed)
    hook('Stop')
    pre(35)
    renamed.unlink()
    hook('Stop')
    last = call(codex=True)['rounds'][-3:]
    assert [r['changes'] for r in last] == [{new.name:'新增'},{new.name:'删除',renamed.name:'新增'},{renamed.name:'删除'}]
    for f in support.rglob('*'):
        if f.is_file():
            raw=f.read_bytes()
            assert b'never-save' not in raw and '后文不应持久化'.encode() not in raw
    assert list(project.iterdir()) == [path] and path.read_text() == '双方重叠'
    print('隔离采集通过　相同前后端点去重、并发归属未知、增移删、敏感标题和原工程保护')
    n = len(call()['rounds'])
    pre(38)
    path.write_text('暂不确定范围')
    hook('PostInvocation',workspacePaths=[str(project),str(other)])
    assert call(error=True)
    hook('PostInvocation', invocationNum=1)
    hook('Stop')
    assert len(call()['rounds']) == n
    pre(41)
    assert call()['rounds'][-1]['status']=='incomplete'
    path.write_text('中断后后台退出')
    hook('Stop', fullyIdle=None)
    hook('Stop', fullyIdle=False, terminationReason='ERROR')
    pre(42)
    assert len(call()['rounds'])==n+1
    hook('Stop')
    assert len(call()['rounds'])==n+2 and call()['rounds'][-1]['status']=='interrupted'
    print('会话边界通过　目录数变化、缺失空闲信号、后台退出前发生错误')
    pre(47)
    pre(41)  # A delayed retry must not overwrite the new task's step.
    path.write_text('迟到的开始事件')
    hook('Stop')
    assert not call()['awaiting_end'] and call()['rounds'][-1]['turn_id']=='step-47'
    print('顺序保护通过　旧任务重发不会替换进行中的新任务')
    n = len(call()['rounds'])
    # Desktop 2.40.0 "Send now": the new input first appeared at Post, not Pre.
    pre(63, lastUserInput='任务甲')
    path.write_text('后台尚未结束')
    hook('Stop', fullyIdle=False, lastUserInput='任务甲')
    hook('SessionStart', lastUserInput='任务甲')
    pre(66, lastUserInput='任务甲')
    hook('PostInvocation', initialNumSteps=66, lastUserInput='任务乙')
    path.write_text('同时处理乙')
    hook('Stop', fullyIdle=False, lastUserInput='任务乙')
    pre(68, lastUserInput='任务乙')
    assert len(call()['rounds']) == n
    path.write_text('共同终点')
    hook('Stop', lastUserInput='任务乙')
    rows = call(codex=True)['rounds']
    assert len(rows) == n+1 and rows[-1]['status']=='overlap' and '归属未知' in rows[-1]['note']
    assert rows[-1]['turn_id']=='step-63' and '任务甲' not in rows[-1]['name']
    pre(66, lastUserInput='任务甲')
    pre(68, lastUserInput='任务乙')
    assert not call()['awaiting_end'] and call()['rounds']==rows
    print('后台交叠通过　立即发送、会话重连、最终空闲、保守归属和后台事件重试')
    pre(71)
    path.write_text('切换工程前的内容')
    hook('PostInvocation', cwd=str(other), workspacePaths=[str(other)])
    assert call(error=True) and not call(cid=B)['rounds']
    assert len(call(codex=True)['rounds']) == n+1
    codex('UserPromptSubmit', 'after-scope-change')
    path.write_text('Codex 接手')
    codex('Stop', 'after-scope-change')
    rows = call(codex=True)['rounds']
    assert [r['status'] for r in rows[-2:]] == ['incomplete','completed']
    assert rows[-1]['before']==rows[-2]['checkpoint'] and rows[-1]['tool']=='codex'
    hook('SessionStart')
    hook('Stop')
    assert not call()['awaiting_end'] and call()['rounds']==rows
    print('项目切换通过　阻断旧面板、不跨目录取样、原工程下一次任务安全接续')
    # Reopen each endpoint on every call. A new process must not need the
    # other client's MCP session or a manual handoff to continue the history.
    previous = path.read_text()
    store = support/'FileTimeMachineRecords'/call()['project_id']
    versions = {}
    # Changing display language never changes the task, its title or its bytes.
    assert call('set_ui_language', language='en')['ui_language']=='en'
    assert call(codex=True)['ui_language']=='en'
    for number, tool in enumerate(('codex', 'antigravity', 'codex'), 1):
        version = f'接力 V{number}'
        if tool == 'codex':
            codex('UserPromptSubmit', version)
        else:
            pre(80)
            pre(81, invocationNum=1)
        path.write_bytes((version+'\r\n').encode())
        if tool == 'codex':
            codex('Stop', version)
            codex('Stop', version)
        else:
            hook('Stop')
            hook('Stop')
        observed = call(codex=tool!='codex')['rounds']
        assert len(observed)==len(rows)+1 and observed==call(codex=tool=='codex')['rounds']
        latest = observed[-1]
        assert latest['tool']==tool and latest['before']==rows[-1]['checkpoint']
        assert latest['changes']=={path.name:'修改'} and latest['status']=='completed'
        assert latest['name']==('Codex 写入初稿' if tool=='codex' else '校订观测')
        assert latest['display_title']=='修改 '+path.name
        versions[latest['checkpoint']] = (version+'\r\n').encode()
        for point, raw in versions.items():
            manifest = json.loads((store/'checkpoints'/f'{point}.json').read_bytes())
            digest = manifest['files'][path.name]['sha256']
            assert hashlib.sha256(raw).hexdigest()==digest and (store/'objects'/digest).read_bytes()==raw
        data = call('review', codex=True, project=str(project), round_id=latest['id'], path=path.name)
        assert '-'+previous in data['diff'] and '+'+version in data['diff'], data
        rows, previous = observed, version
    pre(86)
    hook('Stop')
    codex('UserPromptSubmit','discussion')
    codex('Stop','discussion')
    assert call()['rounds']==rows==call(codex=True)['rounds'] and not call(cid=B)['rounds']
    print('双向接力通过　同一文件 Codex → Antigravity → Codex，逐轮校验前序、内容、重开及纯问答')
    assert rows[0]['display_title']=='建立项目初始快照'
    assert latest['display_title']=='修改 '+path.name
    original=(store/'exports/rounds.json').read_bytes()
    def rename(name, previous='', codex=False, error=False, context=None):
        data=call(codex=codex)
        return call('rename_round',codex=codex,error=error,round_id=latest['id'],previous=previous,
                    name=name,context=context or data['project_id']+':'+data['session_id'])
    assert rename('其他目录',context='different',error=True)
    assert rename('过长'*30,error=True)
    assert rename('第三次接力')['manual_title']=='第三次接力'
    unchanged = {f:hashlib.sha256(f.read_bytes()).digest() for f in store.rglob('*') if f.is_file()}
    assert call('set_ui_language', codex=True, language='zh-CN')['ui_language']=='zh-CN'
    assert call()['ui_language']=='zh-CN' and call()['rounds'][-1]['display_title']=='第三次接力'
    assert unchanged=={f:hashlib.sha256(f.read_bytes()).digest() for f in store.rglob('*') if f.is_file()}
    assert rename('不应覆盖',codex=True,error=True)
    cross=call(codex=True)['rounds'][-1]
    assert cross['display_title']=='第三次接力' and cross['name']==latest['name']
    assert rename('原文校对','第三次接力',codex=True)['manual_title']=='原文校对'
    assert call()['rounds'][-1]['display_title']=='原文校对'
    assert rename('','原文校对')['manual_title']==''
    assert call()['rounds']==rows and original==(store/'exports/rounds.json').read_bytes()
    print('标题通过　真实清单、人工命名、两端持久化、错工程与陈旧写入拒绝、恢复原名及原始记录不变')
    # Exercise a real English task in a later round so the handoff pointer stays intact.
    pre(92,lastUserInput='Update '+path.name)
    path.write_bytes(b'English task\r\n')
    hook('Stop',lastUserInput='Update '+path.name)
    item=call(codex=True)['rounds'][-1]
    assert item['name']=='Update '+path.name and item['display_title']=='Updated '+path.name, item
    assert call('set_ui_language',language='en')['ui_language']=='en'
    assert call(codex=True)['rounds'][-1]==item
    assert call('set_ui_language',language='zh-CN')['ui_language']=='zh-CN'
    print('界面独立通过　英文界面中文任务、中文界面英文任务、手改标题和历史库散列不变')
    return project, support/'FileTimeMachineRecords'/call()['project_id'], cross_round, path.name


if __name__=='__main__':
    with tempfile.TemporaryDirectory(prefix='ftm-app-') as tmp:
        check(Path(tmp).resolve(), Path(sys.argv[1]).resolve(strict=True))
