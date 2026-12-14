"""Read-only source checks. Python 3.11+, no network, no subprocesses."""
import argparse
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
APACHE_2_0_SHA256 = "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"
OFFICIAL_LIGHT_SEAL_SHA256 = "6644390682c692debce0ed08fcaae801ec098ddce6c0c5719def60934bda7786"
OFFICIAL_DARK_SEAL_SHA256 = "50353ad3efb163ba68885bc07db81c8254da0cecded3c8f10f3e002a0b062929"

PRIVATE = re.compile(
    r"/(?:Users|home|Volumes)/|/(?:private/)?var/folders/|[a-z]:[\\/](?:Users|Documents and Settings)[\\/]"
    r"|\.agents[/\\]skills|[\w.+-]{1,64}@[\w.-]+\.[a-z]{2,}|wecha[t]|微信[号]"
    r"|-----BEGIN (?:OPENSSH |RSA |EC )?PRIVATE KEY-----|(?:gh[pousr]_|github_pat_)[\w]{25,}", re.I)
DENY = {".DS_Store", ".agent-memory", ".agents", ".visual-qa", "ANTIGRAVITY_HANDOFF.md",
        "Thumbs.db", ".env", "build.local.json", "__pycache__", "node_modules", "讨论资料"}
BINARY = {".icns", ".png", ".ico", ".gif", ".jpg"}
BRAND_REPLACEABLE = {
    "integrations/antigravity/assets/icon.png",
    "reviewer/icons/icon.icns",
    "reviewer/icons/icon.ico",
    "reviewer/icons/icon.png",
}

ASSETS = {
    "docs/media/book-diff-en.png": "cf93495320b7b4934123f2e36beb2d35dff2b478f1d8f88343e586d8977cfb89",
    "docs/media/book-diff.png": "96212f70611730e2af3f2f8d0d40f8aa8c501632f31d2d7ad63efc90f3a59555",
    "docs/media/demo-file-time-machine-en.gif": "f6c0d5090ede7fa38b7b34ab0eca575e394c1c67dd02444eadd6d44d8833e06c",
    "docs/media/demo-file-time-machine-zh.gif": "e1037f10538464eba21ca5fde905062b10aa93a6a495b9a1ba35bd36903eafec",
    "docs/media/en-preserves-zh.png": "74688f53114186554d6bc40482646d74b9b89f53486f00aed98dc7088cdd8b74",
    "docs/media/hero-file-time-machine.jpg": "0a283907cc93b18e139240e4d40fa81fdb53e6aadc0cadc55c76ec9a546e0507",
    "docs/media/hero-file-time-machine.zh-CN.jpg": "68adddaf11ab679a841aea32ebf9596995832cbd4ffe503c2cb2855a187f5e3d",
    "docs/media/panel-trio-en.png": "ab24ac155bb5e17526ead415f42b55ba8ce5aa6ced843e41024ec9f69da9dd94",
    "docs/media/panel-trio-zh.png": "724ac4176fafd5667f45c41a6acc13fa10b38c1857c1e2e38d8b393bd95bb075",
    "docs/media/picture-diff-en.png": "c388f6ee04765ac527b06db20f8d86033efacc1bf6dd002d4d0a8eb38e361043",
    "docs/media/picture-diff.png": "5ec22c2aaf9634754985157c13d301ef99fd5bdbd03de2d224a5aa47ee809b7e",
    "docs/media/trace-matrix-en.png": "ee8b2c88bc59acbb5f8a0d1c02e697ef5695118f4728f862967248c52040eb37",
    "docs/media/trace-matrix.png": "59d454a5eb06a26bed37d6ae02cda4cd961f8c066e31eb2868cafd5dc855cd4d",
    "integrations/antigravity/assets/icon.png": "d99fef107c3004a5fc2121c48011e6a48f4dea329d76d6707dfdf111b036e7ec",
    "reviewer/icons/icon.icns": "daf28433589dca1c73b4e12718395a7d43504131897f68b52c73824afa9685f2",
    "reviewer/icons/icon.ico": "df7f1e05a75fea5d6beca82f0843748b03078550bbf0bf88095440172a130182",
    "reviewer/icons/icon.png": "d99fef107c3004a5fc2121c48011e6a48f4dea329d76d6707dfdf111b036e7ec",
    "reviewer/web/whale.png": "d3b1e7df8c3f597dc98b635b4e4bb49b9812c7fc70f1141c7b6f73ca9770684d",
    "third_party/unbranded/icon.icns": "94eba2d2ac4f75f218efa4824107bd13cebe392f1cbf6048caadfdd2fa02f09d",
    "third_party/unbranded/icon.ico": "5e082ea5ce4bc35acba759fd1b2711dedbf3a2fbde7f84e0ce6c775a30339583",
    "third_party/unbranded/icon.png": "572768d25993d7e91d5d32b6ab29676a2802f7866238e7b2fc76abcb6b6d36db",
}


def check(ok, message):
    if not ok:
        raise ValueError(message)


def check_binary_header(rel, raw):
    suffix = rel.suffix.lower()
    if suffix == ".png":
        check(raw.startswith(b"\x89PNG\r\n\x1a\n"), f"PNG 格式无效 {rel}")
    elif suffix == ".icns":
        check(raw.startswith(b"icns"), f"ICNS 格式无效 {rel}")
    elif suffix == ".ico":
        check(raw.startswith(b"\x00\x00\x01\x00"), f"ICO 格式无效 {rel}")
    elif suffix == ".gif":
        check(raw.startswith((b"GIF87a", b"GIF89a")), f"GIF 格式无效 {rel}")
    elif suffix == ".jpg":
        check(raw.startswith(b"\xff\xd8\xff"), f"JPEG 格式无效 {rel}")


def local(base, name):
    path = Path(name)
    check(not path.is_absolute() and not re.match(r"^[A-Za-z]:", name), "绝对路径 " + name)
    dest = (base / path).resolve()
    check(ROOT in dest.parents and dest.is_file(), "越界或缺少文件 " + name)
    return dest


def scan(unbranded=False):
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
        posix = rel.as_posix()
        if path.suffix in BINARY:
            # Match reviewed binary assets exactly in official mode.
            # In --unbranded fork mode, allow replacing branded icons and docs/media
            # while still checking magic headers and keeping core non-brand hashes pinned.
            if unbranded and (posix in BRAND_REPLACEABLE or posix.startswith("docs/media/")):
                check(len(raw) > 0, f"空二进制素材 {rel}")
                check_binary_header(rel, raw)
                if posix in BRAND_REPLACEABLE:
                    check(hashlib.sha256(raw).hexdigest() != ASSETS.get(posix),
                          f"--unbranded 模式须先替换官方品牌图标 {rel}")
            else:
                check(ASSETS.get(posix) == hashlib.sha256(raw).hexdigest(), f"需复核素材 {rel}")
            text = ""
        else:
            text = raw.decode("utf-8")
            check(not text.startswith("\ufeff") and "\0" not in text, f"编码 {rel}")
        check(not PRIVATE.search(text) and not PRIVATE.search(posix), f"疑似隐私内容 {rel}")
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


def validate(unbranded=False):
    count = scan(unbranded=unbranded)
    check(hashlib.sha256(local(ROOT, "LICENSE").read_bytes()).hexdigest() == APACHE_2_0_SHA256,
          "LICENSE 必须与 Apache License 2.0 官方纯文本逐字节一致")
    for name in ["LICENSE", "NOTICE", "BRAND_POLICY.md", "SECURITY.md", "CONTRIBUTING.md",
                 "README.md", "docs/VALIDATION.md", "ASSET_PROVENANCE.md", "THIRD_PARTY_NOTICES.md",
                 "third_party/MPL-2.0-SOURCES.txt", "third_party/unbranded/signature-neutral.svg",
                 ".gitignore", ".gitattributes", "scripts/package.py", "scripts/build.example.json",
                 "reader/src/lib.rs", "reviewer/src/main.rs", "reviewer/macos-app.sh",
                 "integrations/mac_preview/build_native.py", "integrations/windows_preview/single.py",
                 "integrations/windows_preview/launcher.rs", "tests/panel.cjs", "tests/antigravity_desktop.py"]:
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
    sig_bytes = local(ROOT, "reviewer/web/signature-primary.svg").read_bytes()
    check(ElementTree.fromstring(sig_bytes).tag.endswith("}svg"), "桌面签章 SVG 无效")
    if unbranded:
        official = {OFFICIAL_LIGHT_SEAL_SHA256, OFFICIAL_DARK_SEAL_SHA256}
        check(hashlib.sha256(sig_bytes).hexdigest() not in official, "--unbranded 模式须先替换桌面官方签章")
        check(all(hashlib.sha256(s).hexdigest() not in official for s in seals), "--unbranded 模式须先替换面板官方签章")
    else:
        check(len(set(seals)) == 2 and seals[0] == sig_bytes, "签章不一致")
        check(hashlib.sha256(sig_bytes).hexdigest() == OFFICIAL_LIGHT_SEAL_SHA256, "亮色签章变化")
        check(any(hashlib.sha256(s).hexdigest() == OFFICIAL_DARK_SEAL_SHA256 for s in seals), "暗色签章变化")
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
    mode = "unbranded" if unbranded else "official"
    print(f"PASS {version} ({mode}) | {count} files | 2 plugins | 7 hook events | {len(rows)} dependencies")
    print("PASS paths, local links, source hygiene, Apache-2.0 LICENSE, metadata and UI assets (offline source checks only)")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--unbranded", action="store_true",
                        help="Validate a modified public fork whose official Tao.S icons and seals have been replaced.")
    opts = parser.parse_args()
    try:
        validate(unbranded=opts.unbranded)
    except (ValueError, OSError, KeyError, SyntaxError) as error:
        raise SystemExit(f"FAIL {error}")
