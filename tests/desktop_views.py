"""Capture only a disposable Tauri WKWebView. No monitor or real account is captured."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess as sp
import tempfile
import zlib

ROOT=Path(__file__).resolve().parents[1]


def png(color):
    def chunk(key,data):
        return struct.pack(">I",len(data))+key+data+struct.pack(">I",zlib.crc32(key+data))
    width,height=680,440
    data=bytearray()
    for y in range(height):
        data.append(0)
        for x in range(width):
            light=abs(y-200-((x+color*32)//12)%48)
            if (x-460)**2+(y-112)**2<52**2:
                data.extend((241,169,80))
            elif light<4:
                data.extend((247,230,184))
            elif y>205+((x+color*32)//12)%48:
                data.extend((40+y//7,108+color*15,140+color*15))
            else:
                data.extend((241-y//10,229-y//8,209-y//9))
    return (b"\x89PNG\r\n\x1a\n"+chunk(b'IHDR',struct.pack(">IIBBBBB",width,height,8,2,0,0,0))+
            chunk(b'IDAT',zlib.compress(data))+chunk(b'IEND',b''))


def seed(home,env,binary,large):
    project=home/'测试时光机'
    project.mkdir()
    def hook(event,n,prompt='',answer=''):
        event=dict(cwd=str(project),session_id="01234567-89ab-4cde-aaaa-123456789abc",turn_id=str(n),
                   hook_event_name=event,prompt=prompt,last_assistant_message=answer,action='enable')
        mode=[] if n else ['--recording']
        data=json.loads(sp.check_output([binary,'--hook',*mode],env=env,cwd=project,
                                        input=json.dumps(event).encode(),timeout=12))
        assert 'error' not in data,data
    for sub in ['观测','图件','草稿','数据']:
        (project/sub).mkdir()
    doc=project/'观测/十二月.md'
    chart=project/'图件/潮位.png'
    old=project/'草稿/旧预报.md'
    huge=project/'数据/冬季卫星影像.tif'
    with huge.open('wb') as handle:
        handle.truncate(10_000_000_000)
    old.write_bytes('旧稿，已归档。\r\n'.encode())
    chart.write_bytes(png(0))
    lines=['# 十二月 · 沿海观测手册','']+[f'{n:02d}　泊位 {n}　潮位观测记录，复核码头刻度。' for n in range(1,91)]
    lines[4]='    早班船 09:25 离港。'
    lines[6]=''
    lines[12]='<a href="https://example.invalid/'+'coast/'*45+'">预报归档</a>'
    lines[15]='\t\t    同时保留前导制表符与空格。'
    doc.write_bytes(('\r\n'.join(lines)+'\r\n').encode())
    if large:
        report=project/'观测/观测报告.html'
        sections=[f'<p id="row-{n}">时间 {n} · 多行文本与长网址 https://example.invalid/observation/{n}/'+'station/'*8+'</p>' for n in range(10000)]
        report.write_bytes(('\n'.join(sections)).encode())
    hook('',0)
    for n in range(1,8):
        hook('UserPromptSubmit',n,'继续')
        (project/'数据/潮位表.csv').write_text('time,level\n'+('09:25,3.0\n'*(300*n)))
        hook('Stop',n)
    hook('UserPromptSubmit',8,'请先阅读文档再调整')
    lines[4]='    早班船 09:40 离港。受冬季风和沿岸流影响，出港前请复核北侧引航标。Updated at 09:40 · 广播须同步到码头值班室。'
    lines[12]=lines[12].replace('coast/','coastline/')+' · 峰值水位已复核。'
    lines[21:22]=['新的潮汐窗口','沿航道内侧通行。','']
    del lines[42:44]
    lines[78]+=' 全部完成。'
    doc.write_bytes(('\r\n'.join(lines)+'\r\n').encode())
    old.unlink()
    huge.unlink()
    if large:
        sections[6000]='<p>第六千行之后的局部更新</p>'
        report.write_bytes(('\n'.join(sections)).encode())
    chart.write_bytes(png(1))
    hook('Stop',8,answer='已更新十二月的潮汐预报和潮位图。')
    digest=hashlib.sha256(os.fsencode(project)).hexdigest()
    store=home/'Library/Application Support/FileTimeMachineRecords'/digest
    rows=json.loads((store/'exports/rounds.json').read_bytes())['rounds']
    assert len(rows)==9
    return store,rows[-1]['id']


def panel(home,env,binary):
    plugin=ROOT/'integrations/file-time-machine'
    source=home/'测试时光机'
    def result(meta):
        params=dict(name='current_rounds',arguments={},_meta=meta)
        message=dict(jsonrpc='2.0',id=1,method='tools/call',params=params)
        output=sp.check_output([binary.with_name('ftm-mcp'),plugin,source],env=env,cwd=source,
                               input=(json.dumps(message)+'\n').encode(),timeout=10)
        return json.loads(json.loads(output)['result']['content'][0]['text'])
    return [result({}),result({'threadId':'01234567-89ab-4cde-aaaa-123456789abc'})]


def build(area,fixtures=None):
    pkg=area/'reviewer'
    shutil.copytree(ROOT/'reviewer',pkg,ignore=shutil.ignore_patterns("gen","target"))
    for mod in ['reader','integrations']:
        (area/mod).symlink_to(ROOT/mod)
    if fixtures:
        web=pkg/'web'
        page=(ROOT/'integrations/file-time-machine/launcher.html').read_text()
        head,body=page.split('<script>')
        js,tail=body.split('</script>')
        (web/'panel.html').write_text(head+'<script src="panel-case.js"></script><script src="panel.js"></script>'+tail)
        (web/'panel.js').write_text(js)
        (web/'panel-case.js').write_text('const panelFixtures='+json.dumps(fixtures)+';\n'+(ROOT/'tests/panel_views.js').read_text())
    from mac_connections import intercept_setup, SETUP_PROBE
    intercept_setup(pkg)
    config=pkg/'tauri.conf.json'
    # A covered test window must continue polling UI assertions. This option
    # belongs only to the disposable QA build, never to the shipped app.
    config.write_text(config.read_text().replace('local.file-time-machine.review','local.file-time-machine.qa22')
                      .replace('"center": true', '"backgroundThrottling": "disabled", "center": true'))
    p=pkg/'Cargo.toml'
    p.write_text(p.read_text().replace('name = "ftm-review"','name = "ftm-review-shots"').replace('tauri = {', '''objc2-web-kit = { version="0.3.2", default-features=false, features=["WKSnapshotConfiguration","WKWebView","objc2-app-kit","block2"] }
objc2-app-kit = { version="0.3.2", default-features=false, features=["NSImage","NSWindow","NSEvent","NSGraphicsContext"] }
objc2-foundation = { version="0.3.2", default-features=false, features=["NSData","NSError"] }
block2 = "0.6.2"
tauri = {'''))
    p=pkg/'src/main.rs'
    p.write_text(p.read_text().replace('fn main() {','fn main() {'+SETUP_PROBE).replace('generate_handler![read_book, open_brand]', 'generate_handler![read_book, open_brand, capture, qa_case]')+'''
#[tauri::command]
fn qa_case() -> String { std::env::var("FTM_CASE").unwrap() }
#[tauri::command]
async fn capture(window: tauri::WebviewWindow, name: String) -> Result<(), String> {
    if let Some(lang)=name.strip_prefix("menu:") {
        let mut count = 0;
        let en = lang == "en";
        let title = window.title().map_err(|e|e.to_string())?;
        if !title.starts_with(if en { "PageWake" } else { "文件时光机" }) {
            return Err(format!("Wrong title: {title}"));
        }
        for item in window.app_handle().menu().unwrap().items().unwrap(){
            if let Some(file) = item.as_submenu(){
                let name = file.text().unwrap();
                if name=="文件" || name=="File" {
                    count+=1;
                    if name!=(if en {"File"} else {"文件"}) || file.get("history").is_none(){
                        return Err(format!("Missing history menu: {name}"));
                    }
                }
            }
        }
        if count!=1{return Err(format!("Expected one File menu, got {count}"));}
        return Ok(())
    }
    if let Some(lang)=name.strip_prefix("language:") {
        assert!(std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join(".qa-fixture").is_file());
        return ftm_reader::storage::language::set(lang).map_err(|e|e.message().into());
    }
    if let Some(key)=name.strip_prefix("key:") {
        // Send to this one disposable NSWindow only, not the system event queue.
        let (code,ch)=match key {
            "tab"=>(48,9), "down"=>(125,0xf701), "escape"=>(53,27), "space"=>(49,32),
            "right"=>(124,0xf703), "left"=>(123,0xf702),
            _=>return Err("unknown QA key".into()),
        };
        return window.with_webview(move |w|unsafe{
            use objc2_app_kit::{NSEvent,NSEventType,NSEventModifierFlags,NSWindow};
            use objc2_foundation::{NSPoint,NSString};
            let win=&*(w.ns_window() as *const NSWindow);
            let text=NSString::from_str(&char::from_u32(ch).unwrap().to_string());
            for kind in [NSEventType::KeyDown,NSEventType::KeyUp]{
                let event=NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                    kind,NSPoint::default(),NSEventModifierFlags::empty(),1.,win.windowNumber(),None,&text,&text,false,code).unwrap();
                win.sendEvent(&event);
            }
        }).map_err(|e|e.to_string());
    }
    if name=="narrow" || name=="wide" {
        window.set_min_size(Some(tauri::LogicalSize::new(320,580))).unwrap();
        window.set_size(tauri::LogicalSize::new(if name=="narrow"{350}else{512},890)).unwrap();
        return Ok(())
    }
    if let Some(text)=name.strip_prefix("log:"){println!("QA {text}");return Ok(())}
    if name=="end" {window.close().unwrap();return Ok(())}
    if name=="small" { window.set_size(tauri::LogicalSize::new(1080,700)).unwrap();return Ok(()) }
    if name=="normal" { window.set_size(tauri::LogicalSize::new(1280,820)).unwrap();return Ok(()) }
    assert!(name.chars().all(|ch|ch.is_ascii_alphanumeric()||ch=='-'));
    let path=std::path::PathBuf::from(std::env::var_os("FTM_SHOTS").unwrap()).join(format!("{name}.tiff"));
    let (tx,rx) = std::sync::mpsc::channel();
    window.with_webview(move |w| unsafe {
        let view = &*(w.inner() as *const objc2_web_kit::WKWebView);
        let block = block2::RcBlock::new(move |img:*mut objc2_app_kit::NSImage,_err:*mut objc2_foundation::NSError|{
            if !img.is_null() {
                let tiff=(*img).TIFFRepresentation().unwrap();
                std::fs::write(&path,tiff.to_vec()).unwrap();
                let _=tx.send(());
            }
        });
        view.takeSnapshotWithConfiguration_completionHandler(None, &block);
    }).map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(5)).map_err(|_|"snapshot".to_string())
}
''')
    with (pkg/'web/compare.js').open('a') as out:
        out.write('\n'+(ROOT/'tests/desktop_views.js').read_text())
    # WKWebView can retain preferences across builds even when HOME is isolated.
    key = 'ftm.qa.reading.' + os.urandom(10).hex()
    for name in ('app.js', 'cleanup.js', 'compare.js'):
        js = pkg/'web'/name
        js.write_text(js.read_text().replace('ftm.reading', key))
    # In the throwaway build only, make the native folder picker return
    # cancellation, an unsafe destination, then the fixture's export folder.
    src=p.read_text()
    a=src.index('|| rfd::FileDialog::new()',src.index('reader.cleanup.handle'))
    b=src.index('.pick_folder()',a)+len('.pick_folder()')
    p.write_text(src[:a]+'''||{
        use std::sync::atomic::AtomicUsize;
        static ATTEMPT: AtomicUsize=AtomicUsize::new(0);
        let home=std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
        assert_eq!(std::env::var("FTM_CASE").unwrap(),"purge");
        assert!(home.join(".qa-fixture").is_file());
        match ATTEMPT.fetch_add(1,Ordering::Relaxed) {
            0=>None, 1=>Some(home.join("测试时光机")), _=>Some(home.join("导出"))
        }
    }'''+src[b:])
    sp.run(['cargo','build','--offline','-j4'],check=True,cwd=pkg)
    exe=area/'ftm-review-shots'
    shutil.copy2(Path(os.environ['CARGO_TARGET_DIR'])/'debug/ftm-review-shots',exe)
    return exe


def temporary_install(area,home,env,exe,archive,connect=True):
    from uninstall import PLUGIN
    assert archive and home.parent==area and (home/'.qa-fixture').is_file()
    assert env['CODEX_HOME']==str(home/'.codex') and env['HOME']==str(home)
    def local(*args,data=None):
        return sp.check_output(args,env=env,cwd=home,input=json.dumps(data).encode() if data else None,timeout=30)
    local('/usr/bin/ditto','-x','-k',archive.resolve(strict=True),area/'package')
    local('/bin/sh',area/'reviewer/macos-app.sh',exe,home/'Applications',area/'package/文件时光机.app/Contents/Resources')
    app=home/'Applications/文件时光机.app/Contents/MacOS/ftm-review'
    if not connect:
        return app
    cli=os.environ['FTM_TEST_CODEX_CLI']
    for host in json.loads(local(app,'--connections'))['hosts']:
        assert host['state']['action']=='install'
        result=json.loads(local(app,'--qa-setup',data=dict(host=host['id'],state=host['state'],operation='install')))
        assert 'Ok' in result,result
        if host['id']=='codex':
            local(cli,'plugin','marketplace','add',home/'Library/Application Support/FileTimeMachinePlugin/marketplace')
            local(cli,'plugin','add',PLUGIN)
    return app


def run(binary,output,which,archive):
    output.mkdir(exist_ok=True,parents=True)
    with tempfile.TemporaryDirectory(prefix="ftm-wk-") as tmp:
        area=Path(tmp).resolve()
        home=area/'验收 用户'
        (home/'Library/Application Support').mkdir(parents=True)
        (home/'tmp').mkdir()
        (home/'.codex').mkdir()
        (home/'.qa-fixture').touch()
        env={'HOME':str(home),'CODEX_HOME':str(home/'.codex'),'TMPDIR':str(home/'tmp')+'/',
             'LANG':'zh_CN.UTF-8','LC_ALL':'zh_CN.UTF-8','PATH':'/usr/bin:/bin:/usr/sbin:/sbin','FTM_SHOTS':str(area)}
        if 'first' in which:
            assert which==['first'], 'Use a separate empty profile for the first launch'
            store,selected=home/'empty',''
            which=['first','reopen']
        else:
            store,selected=seed(home,env,binary.resolve(),'large' in which)
        exe=build(area,panel(home,env,binary.resolve()) if 'panel' in which else None)
        args={'first':[],'reopen':[],'panel':['--browse'],'storage':[], 'cleanup':[], 'purge':[], 'browse':['--browse'],'book':['--native','--history',store,
              '--round',selected,'--path','观测/十二月.md']}
        args['large']=[*args['book'][:-1],'观测/观测报告.html']
        args['preferences']=args['fullscreen']=args['book']
        def preserved():
            return {f.relative_to(store):hashlib.sha256(f.read_bytes()).hexdigest()
                    for folder in ('checkpoints','exports','objects') for f in (store/folder).rglob('*') if f.is_file()}
        for start in which:
            test_exe=exe
            if start=='first':
                empty_app=test_exe=temporary_install(area,home,env,exe,archive,connect=False)
            if start=='reopen':
                test_exe=empty_app
            if start in ('cleanup','purge'):
                from uninstall import tree
                if start=='purge':
                    assert start==which[-1]
                    (home/'导出').mkdir()
                original=preserved()
                source=tree(home/'测试时光机')
                test_exe=temporary_install(area,home,env,exe,archive)
            if start=='storage':
                original=preserved()
                content=b'Temporary unpublished object for the cleanup confirmation test.'
                orphan=store/'objects'/hashlib.sha256(content).hexdigest()
                with orphan.open('xb') as handle:
                    handle.write(content)
                orphan.chmod(0o600)
            env['FTM_CASE']=start
            result=sp.run([test_exe,*args[start]],env=env,cwd=home,timeout=90,stdout=sp.PIPE,text=True)
            print(result.stdout,flush=True)
            for pic in area.glob('*.tiff'):
                for flag,suffix in (([],''),(['-Z','1120'],'-small')):
                    sp.run(['sips','-s','format','png',*flag,pic,'--out',output/(pic.stem+suffix+'.png')],
                           check=True,stdout=sp.DEVNULL)
                pic.unlink()
            assert result.returncode==0 and 'QA PASS' in result.stdout and 'FAIL' not in result.stdout
            if start in ('first','reopen'):
                assert not list(home.rglob('rounds.json')) and not any((home/'.codex').iterdir())
                assert not (home/'.gemini/config/plugins/file-time-machine').exists()
            if start=='storage':
                assert not orphan.exists() and original==preserved(), '清理只能移除本次测试的孤立对象'
            if start in ('cleanup','purge'):
                assert not test_exe.exists() and source==tree(home/'测试时光机')
                if start=='cleanup':
                    assert original==preserved(), '卸载应用须保留历史与工程状态'
                else:
                    backup,=(home/'导出').iterdir()
                    assert not store.exists() and (backup/'storage-policy.json').is_file()
                    assert all(hashlib.sha256((backup/store.name/f).read_bytes()).hexdigest()==digest
                               for f,digest in original.items())
                    print('PASS 实窗彻底卸载后备份与九轮样本一致',flush=True)


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary',type=Path)
    parser.add_argument('output',type=Path)
    parser.add_argument('cases',nargs='+',choices=['first','storage','book','browse','large','preferences','panel','fullscreen','cleanup','purge'])
    parser.add_argument('--mac-archive',type=Path)
    args=parser.parse_args()
    run(args.binary,args.output,args.cases,args.mac_archive)
