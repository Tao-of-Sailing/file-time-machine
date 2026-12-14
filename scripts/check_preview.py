"""Verify the two release ZIPs. Run only from a clean public checkout."""
import argparse
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path, PurePosixPath
import plistlib
import re
import shutil
import stat
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
import tomllib
import uuid
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
VERSION = json.loads((ROOT / 'integrations/file-time-machine/plugin.json').read_bytes())['version']
TARGET = 'x86_64-pc-windows-gnullvm'


def require(condition, message):
    if not condition:
        raise ValueError(message)


def runtime(executable, home):
    """Check the same executable on its native OS, without attaching either desktop client."""
    support = home / 'Library/Application Support'
    project = home / '临时 project'
    config = home / '.codex'
    for folder in (support, project, config):
        folder.mkdir(parents=True)
    env = dict(os.environ, HOME=str(home), CFFIXED_USER_HOME=str(home), USERPROFILE=str(home),
               LOCALAPPDATA=str(support), CODEX_HOME=str(config), APPDATA=str(home))
    env.pop('FTM_WINDOW_ACK', None)

    def run(*args, payload=b'', extra_env=None):
        run_env = env if not extra_env else {**env, **extra_env}
        return subprocess.run([executable, *args], cwd=project, env=run_env, input=payload,
                              check=True, stdout=subprocess.PIPE, timeout=25).stdout

    require(run('--self-check').strip() == b'ftm-review ok', 'startup')
    require(b'snapshot' in run('--cli', '--help'), 'CLI dispatch')

    def rpc(server, method, extra_env=None, **params):
        req = dict(jsonrpc='2.0', method=method, id=1, params=params)
        reply = json.loads(run(server, payload=(json.dumps(req)+'\n').encode(), extra_env=extra_env))['result']
        require(not reply.get('isError'), f'{method}: {reply}')
        return reply

    def language(server, new=None, extra_env=None):
        result = rpc(server, 'tools/call', extra_env=extra_env, name='set_ui_language' if new else 'current_rounds',
                     arguments={'language':new} if new else {})
        return json.loads(result['content'][0]['text'])['ui_language']

    cx, ag = '--mcp', '--antigravity-mcp'
    for server in (cx, ag):
        require(rpc(server, 'initialize')['serverInfo']['version'] == VERSION, 'MCP version')
        page = rpc(server, 'resources/read', uri='ui://file-time-machine/launcher.html')['contents'][0]['text']
        require(page == (ROOT/'integrations/file-time-machine/launcher.html').read_text(encoding='utf-8'), 'panel mismatch')
        require(language(server, extra_env={'LC_ALL': 'en_US.UTF-8', 'LANG': 'en_US.UTF-8'}) == 'en', 'expected OS English default')
        require(language(server, extra_env={'LC_ALL': 'zh_CN.UTF-8', 'LANG': 'zh_CN.UTF-8'}) == 'zh-CN', 'expected OS Simplified Chinese default')
    require(language(cx, 'en', extra_env={'LC_ALL': 'zh_CN.UTF-8'}) == language(ag, extra_env={'LC_ALL': 'zh_CN.UTF-8'}) == 'en', 'Codex to Antigravity')
    require(language(ag, 'zh-CN', extra_env={'LC_ALL': 'en_US.UTF-8'}) == language(cx, extra_env={'LC_ALL': 'en_US.UTF-8'}) == 'zh-CN', 'Antigravity to Codex')
    require(not list(project.iterdir()) and not list(support.rglob('rounds.json')), 'unexpected recording')
    print('PASS native startup, CLI, both MCP resources, OS-default + shared language, no recording')


def check_mac(archive):
    base = '文件时光机.app/Contents/'
    with ZipFile(archive) as z:
        files = z.infolist()
        require(files and len(files) == len(set(z.namelist())) and z.testzip() is None, 'Mac ZIP integrity')
        for f in files:
            require(f.filename.startswith(base) and '..' not in PurePosixPath(f.filename).parts
                    and not stat.S_ISLNK(f.external_attr >> 16), 'unexpected Mac entry')
        info = plistlib.loads(z.read(base+'Info.plist'))
        require(info['CFBundleShortVersionString'] == VERSION.split('-')[0], 'bundle version')
        require(info['CFBundleExecutable']=='ftm-review' and info['CFBundleIdentifier']=='local.file-time-machine.review',
                'bundle identity')
        binaries = [f.filename for f in files if f.external_attr >> 16 & 0o111]
        require(binaries == [base+'MacOS/ftm-review'], 'expected one executable')
        res = base+'Resources/'
        require(z.read(res+'icon.icns') == (ROOT/'reviewer/icons/icon.icns').read_bytes(), 'Mac icon')
        for plugin in ('plugin/.codex-plugin/plugin.json','antigravity/plugin.json'):
            require(json.loads(z.read(res+plugin))['version'] == VERSION, plugin)
        with ZipFile(BytesIO(z.read(res+'第三方说明.zip'))) as legal:
            names = set(legal.namelist())
            require(legal.testzip() is None and names, 'license bundle')
            required_legal = {'LICENSE', 'NOTICE', 'BRAND_POLICY.md', 'ASSET_PROVENANCE.md',
                              'THIRD_PARTY_NOTICES.md', 'MPL-2.0-SOURCES.txt', 'Unicode-LICENSE.txt',
                              'option-ext-0.2.0/LICENSE.txt'}
            require(required_legal.issubset(names), 'missing project or MPL legal notices in Mac ZIP')
            require(sha256(legal.read('LICENSE')).hexdigest() == 'cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30',
                    'non-standard Apache-2.0 LICENSE in Mac ZIP')
    with TemporaryDirectory() as tmp:
        stage = Path(tmp).resolve()
        subprocess.run(['ditto','-x','-k',archive,stage],check=True)
        app = stage / '文件时光机.app'
        exe = app / 'Contents/MacOS/ftm-review'
        subprocess.run(['codesign','--verify','--strict',app],check=True)
        require(subprocess.check_output(['lipo','-archs',exe]).strip()==b'arm64','Mac CPU')
        runtime(exe, stage / '测试 用户')
        subprocess.run(['node','tests/panel.cjs',app/'Contents/Resources/plugin/launcher.html'],cwd=ROOT,check=True)


def check_windows(archive, stage):
    with ZipFile(archive) as z:
        require(z.namelist() == ['文件时光机.exe'], 'expected one Windows executable')
        data = z.read('文件时光机.exe')
    header, = struct.unpack_from('<I', data, 60)
    require(data[:2]==b'MZ' and data[header:header+6]==b'PE\0\0\x64\x86', 'Windows CPU')
    require(VERSION.encode('utf-16le') in data, 'Windows version')
    for marker in (b'MPL-2.0-SOURCES.txt', b'BRAND_POLICY.md', b'THIRD_PARTY_NOTICES.md'):
        require(marker in data, 'missing embedded legal notice ' + marker.decode())
    # The outer GUI launcher accepts no CLI arguments. Send only its verified
    # embedded runtime and loader to the native Windows test job.
    cache = Path(os.environ['CARGO_TARGET_DIR'])
    registry = Path(os.environ.get('CARGO_HOME',Path.home()/'.cargo'))/'registry/src'
    lock = tomllib.loads((ROOT/'reviewer/Cargo.lock').read_text(encoding='utf-8'))
    sdk = next(p['version'] for p in lock['package'] if p['name']=='webview2-com-sys')
    dll, = registry.glob(f'index.crates.io-*/webview2-com-sys-{sdk}/x64/WebView2Loader.dll')
    stage.mkdir(parents=True, exist_ok=False)
    for name, src in [('文件时光机.exe',cache/TARGET/'release/ftm-review.exe'),(dll.name,dll)]:
        content = src.read_bytes()
        require(content and content in data, 'missing embedded '+name)
        (stage/name).write_bytes(content)


def package(platform, source, out):
    mac = platform=='mac'
    label = 'macOS-arm64' if mac else 'Windows-x64'
    original = source/f'文件时光机-{label}-{VERSION}.zip'
    suffix = 'macos-arm64-adhoc' if mac else 'windows-x64-unsigned'
    dest = out/f'file-time-machine-{VERSION}-{suffix}.zip'
    digest = sha256(original.read_bytes()).hexdigest()
    require(original.with_suffix('.zip.sha256').read_text(encoding='utf-8').split()[0] == digest,'hash mismatch')
    if mac:
        check_mac(original)
    else:
        check_windows(original, source/'windows-probe')
    out.mkdir(parents=True, exist_ok=True)
    require(not dest.exists() and not dest.with_suffix('.zip.sha256').exists(), 'output already exists')
    shutil.copyfile(original,dest)
    dest.with_suffix('.zip.sha256').write_text(f'{digest}  {dest.name}\n', encoding='utf-8', newline='\n')
    print('PASS',dest.name,digest)


if __name__ == '__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('operation',choices=['version','mac','windows','windows-test'])
    parser.add_argument('--tag')
    parser.add_argument('--from-dir',type=Path)
    parser.add_argument('--output',type=Path)
    args=parser.parse_args()
    require(re.fullmatch(r'\d+\.\d+\.\d+(?:-preview\.\d+)?',VERSION),'unexpected version')
    require(args.tag is None or args.tag=='v'+VERSION,'tag must match plugin version')
    require('<key>CFBundleShortVersionString</key><string>'+VERSION.split('-')[0]+'</string>'
            in (ROOT/'reviewer/macos-app.sh').read_text(encoding='utf-8'), 'Mac version')
    require('src="i18n.js"' in (ROOT/'reviewer/web/index.html').read_text(encoding='utf-8'), 'missing i18n script')
    if args.operation=='version':
        print(VERSION)
    elif args.operation=='windows-test':
        require(sys.platform=='win32','requires Windows')
        base = Path(os.environ['LOCALAPPDATA']) / 'Temp' if os.environ.get('LOCALAPPDATA') else Path(os.environ['TEMP'])
        # Python 3.13 TemporaryDirectory uses mode 0o700, which injects an OWNER RIGHTS
        # ACE on Windows. Use a normal inherited directory under %LOCALAPPDATA%\Temp,
        # matching a real user profile and reader/tests/storage.rs.
        temp = base / f'ftm-win-check-{uuid.uuid4().hex}'
        temp.mkdir()
        try:
            runtime(args.from_dir.resolve()/'文件时光机.exe', temp.resolve()/'测试 用户')
        finally:
            shutil.rmtree(temp, ignore_errors=True)
    else:
        package(args.operation,args.from_dir.resolve(),args.output.resolve())
