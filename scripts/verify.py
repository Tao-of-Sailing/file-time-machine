"""Read-only source checks. Python 3.11+, no network, no subprocesses."""
import base64
import hashlib
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import tomllib
from urllib.parse import unquote, urlsplit
from xml.etree import ElementTree

ROOT = Path(__file__).resolve().parents[1]
PRIVATE = re.compile(
    r"/(?:Users|home|Volumes)/|/(?:private/)?var/folders/|[a-z]:[\\/](?:Users|Documents and Settings)[\\/]"
    r"|\.agents[/\\]skills|[\w.+-]{1,64}@[\w.-]+\.[a-z]{2,}|wecha[t]|微信[号]"
    r"|-----BEGIN (?:OPENSSH |RSA |EC )?PRIVATE KEY-----|(?:gh[pousr]_|github_pat_)[\w]{25,}", re.I)
DENY = {".DS_Store", ".agent-memory", ".agents", ".visual-qa", "ANTIGRAVITY_HANDOFF.md",
        "Thumbs.db", ".env", "build.local.json", "__pycache__", "node_modules", "讨论资料"}
BINARY = {".icns", ".png", ".ico", ".gif", ".jpg"}


ASSETS = {
    "docs/media/book-diff.png": "9e47eec88c0da8e02d265032c7929197448d89354bcf637079ad120089c9d79c",
    "docs/media/demo-file-time-machine-en.gif": "c2e5d434e238994f55e6d2f1c2fe2383b72af815066420a02590ca552ce1a13c",
    "docs/media/demo-file-time-machine-zh.gif": "22f73774988f5d46b7b8fd88fd8398279280399bd2f6feabcf98c8669b169dd0",
    "docs/media/hero-file-time-machine.jpg": "932d4b1b12569043af6716589d2fae0b810bdea5b398c202a877bbe9e15a0f6f",
    "docs/media/hero-file-time-machine.zh-CN.jpg": "280b970d52da6e787cc0fc9c458a09e252ff4c95c7a91f5db57ea170af093cd0",
    "docs/media/panel-trio-en.png": "341156ff24be6ca07949d3ea94136f0b8a27d766c9586cb230d56c93090582a1",
    "docs/media/panel-trio-zh.png": "c06b759fb755ad43a74071df83f6342aed8dd3d41fda73e1613cf4f36a3dc834",
    "docs/media/picture-diff.png": "d1a72be7cfae6df0191e7fb40f41f0e82b019bbbfec48f8fe03b6bd2e44ffcd8",
    "docs/media/trace-matrix.png": "f1957e978da987d83199c3ac9872e0a38e11556569167d98a70040e4b2a5fe82",
    "integrations/antigravity/assets/icon.png": "d99fef107c3004a5fc2121c48011e6a48f4dea329d76d6707dfdf111b036e7ec",
    "reviewer/icons/icon.icns": "daf28433589dca1c73b4e12718395a7d43504131897f68b52c73824afa9685f2",
    "reviewer/icons/icon.ico": "df7f1e05a75fea5d6beca82f0843748b03078550bbf0bf88095440172a130182",
    "reviewer/icons/icon.png": "d99fef107c3004a5fc2121c48011e6a48f4dea329d76d6707dfdf111b036e7ec",
    "reviewer/web/whale.png": "d3b1e7df8c3f597dc98b635b4e4bb49b9812c7fc70f1141c7b6f73ca9770684d",
}


def check(ok, message):
    if not ok:
        raise ValueError(message)


def local(base, name):
    path = Path(name)
    check(not path.is_absolute() and not re.match(r"^[A-Za-z]:", name), "绝对路径 " + name)
    dest = (base / path).resolve()
    check(ROOT in dest.parents and dest.is_file(), "越界或缺少文件 " + name)
    return dest


def scan():
    count = 0
    for path in ROOT.rglob("*"):
        rel = path.relative_to(ROOT)
        if rel.parts[0] == ".git":
            continue
        check(not path.is_symlink() and not getattr(path, "is_junction", lambda: False)(), f"链接 {rel}")
        check(path.name not in DENY and path.suffix.lower() not in {".pyc", ".zip", ".dll", ".exe", ".app", ".log"},
              f"请移出非源码项 {rel}")
        if path.is_dir():
            continue
        raw = path.read_bytes()
        count += 1
        if path.suffix in BINARY:
            # Match reviewed binary assets exactly. Random bytes and C2PA certificate
            # fields are not UTF-8 source text.
            check(ASSETS.get(rel.as_posix()) == hashlib.sha256(raw).hexdigest(), f"需复核素材 {rel}")
            text = ""
        else:
            text = raw.decode("utf-8")
            check(not text.startswith("\ufeff") and "\0" not in text, f"编码 {rel}")
        check(not PRIVATE.search(text) and not PRIVATE.search(rel.as_posix()), f"疑似隐私内容 {rel}")
        if path.suffix == ".md":
            for link in re.findall(r'\]\(([^)]+)\)', text):
                u = urlsplit(link.strip("<>"))
                if not u.scheme and u.path:
                    local(path.parent, unquote(u.path))
        elif path.suffix == ".py":
            compile(text, str(rel), "exec")
        elif path.suffix == ".json":
            json.loads(text)
        elif path.suffix == ".rs":
            for ref in re.findall(r'include_(?:str|bytes)!\(\s*"([^"]+)"', text):
                local(path.parent, ref)
    return count


class Resources(HTMLParser):
    def __init__(self, page):
        super().__init__()
        self.folder = page.parent
        self.assets = []
        self.seals = []
        self.feed(page.read_text(encoding="utf-8"))
        self.close()

    def handle_starttag(self, tag, attrs):
        if tag not in {"script", "link", "img"}:
            return
        link = dict(attrs).get("href" if tag == "link" else "src")
        if not link:
            return
        if link.startswith("data:image/svg+xml;base64,"):
            raw = base64.b64decode(link.partition(",")[2], validate=True)
            check(ElementTree.fromstring(raw).tag.endswith("}svg") and not PRIVATE.search(raw.decode()), "签章无效")
            self.seals.append(raw)
        else:
            self.assets.append(local(self.folder, link).name)


def data(name):
    return json.loads(local(ROOT, name).read_bytes())


def validate():
    count = scan()
    for name in ["README.md","docs/VALIDATION.md","ASSET_PROVENANCE.md","THIRD_PARTY_NOTICES.md",
                 ".gitignore",".gitattributes","scripts/package.py","scripts/build.example.json","reader/src/lib.rs",
                 "reviewer/src/main.rs","reviewer/macos-app.sh","integrations/mac_preview/build_native.py",
                 "integrations/windows_preview/single.py","integrations/windows_preview/launcher.rs",
                 "tests/panel.cjs","tests/antigravity_desktop.py"]:
        check(local(ROOT, name).stat().st_size > 0, "空文件 " + name)
    cx = "integrations/file-time-machine/"
    ag = "integrations/antigravity/"
    version = data(cx+"plugin.json")["version"]
    check(version == data(ag+"plugin.json")["version"] == data("reviewer/tauri.windows.conf.json")["version"], "版本冲突")
    page = local(ROOT, cx+"launcher.html")
    check(f'version: "{version}"' in page.read_text(encoding="utf-8"), "面板版本冲突")
    for base in (cx, ag):
        check(data(base+"plugin.json")["name"] == "file-time-machine", "插件名称不一致")
        check("name: task-history" in local(ROOT,base+"skills/task-history/SKILL.md").read_text(encoding="utf-8"), "Skill 不完整")
    check(set(data(cx+"hooks/hooks.json")["hooks"]) == {"UserPromptSubmit","Stop","Interrupt"}, "Codex 事件不完整")
    hooks = data(ag+"hooks.json")["file-time-machine"]
    check(hooks["enabled"] and set(hooks)-{"enabled"} == {"SessionStart","PreInvocation","PostInvocation","Stop"}, "Desktop 事件不完整")
    local(ROOT/cx,data(cx+"mcp.json")["mcpServers"]["history"]["command"])
    check(data(ag+"mcp_config.json")["mcpServers"]["history"]["args"] == ["--antigravity-mcp"], "Desktop MCP 参数错误")
    check(local(ROOT/ag,data(ag+"plugin.json")["logo"]).read_bytes() == local(ROOT,"reviewer/icons/icon.png").read_bytes(), "图标不一致")
    app = data("reviewer/tauri.conf.json")
    for icon in app["bundle"]["icon"]:
        local(ROOT/"reviewer",icon)
    index = Resources(local(ROOT/"reviewer", app["build"]["frontendDist"]+"/index.html"))
    check({"cleanup.js","cleanup.css","reading.js","whale.png"} <= set(index.assets), "书页入口不完整")
    seals = Resources(page).seals
    check(len(set(seals)) == 2 and seals[0] == local(ROOT,"reviewer/web/signature-primary.svg").read_bytes(), "签章不一致")
    check(any(hashlib.sha256(s).hexdigest() == "50353ad3efb163ba68885bc07db81c8254da0cecded3c8f10f3e002a0b062929"
              for s in seals), "暗色签章变化")
    ids = set()
    for project in ("reader","reviewer"):
        tomllib.loads(local(ROOT,project+"/Cargo.toml").read_text(encoding="utf-8"))
        for pkg in tomllib.loads(local(ROOT,project+"/Cargo.lock").read_text(encoding="utf-8"))["package"]:
            if "source" in pkg:
                ids.add(pkg["name"]+"-"+pkg["version"])
    rows = data("third_party/rust-notices.json")
    check(len({r["id"] for r in rows}) == len(rows) == 262, "依赖清单变化，请重新核对目标平台")
    for row in rows:
        check(row["id"] in ids and row["target"] in {"M","MW","W"}, "依赖记录失配")
        digests = list(row["files"].values()) or [row["external"]["sha256"]]
        check(all(re.fullmatch("[0-9a-f]{64}", h) for h in digests), "许可摘要缺失")
    for key, digest in [("WebView2","0af8f1b807512aae39c2ac1aa4d0cae65cabecb6fd554b8439a5162a0d6eca55"),
                        ("Unicode","e7a93b009565cfce55919a381437ac4db883e9da2126fa28b91d12732bc53d96")]:
        check(hashlib.sha256(local(ROOT,"third_party/"+key+"-LICENSE.txt").read_bytes()).hexdigest()==digest, "许可原文变化")
    print(f"PASS {version} | {count} files | 2 plugins | 7 hook events | {len(rows)} dependencies")
    print("PASS paths, local links, source hygiene, metadata and UI assets (offline source checks only)")


if __name__ == "__main__":
    try:
        validate()
    except (ValueError, OSError, KeyError, SyntaxError) as error:
        raise SystemExit(f"FAIL {error}")
