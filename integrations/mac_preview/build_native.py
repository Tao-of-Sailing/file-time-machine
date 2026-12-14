"""Build the portable macOS arm64 preview from offline Rust release binaries."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import os
from zipfile import ZIP_DEFLATED, ZipFile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE.parent))
from install import plugin_files, write_json

VERSION = json.loads((HERE.parent/"file-time-machine/plugin.json").read_bytes())["version"]
LABEL = "文件时光机-macOS-arm64-" + VERSION
APP = "文件时光机.app"


def verify_binary(path):
    architecture = subprocess.check_output(["/usr/bin/lipo", "-archs", path], text=True).strip()
    if architecture != "arm64":
        raise ValueError(f"{path.name} 不是原生 arm64 可执行文件")
    subprocess.run(["/usr/bin/codesign", "--verify", "--strict", path], check=True)
    data = path.read_bytes()
    if any(bytes(p) in data for p in (Path.home(), ROOT)):
        raise ValueError(f"{path.name} 含有开发机路径。请使用路径重映射重新构建。")


def licenses(stage, registry, platform="M"):
    legal = stage/"第三方说明"
    legal.mkdir()
    source = ROOT/"third_party"
    for doc in ("LICENSE", "NOTICE", "BRAND_POLICY.md", "ASSET_PROVENANCE.md", "THIRD_PARTY_NOTICES.md"):
        shutil.copy2(ROOT/doc, legal)
    shutil.copy2(source/"MPL-2.0-SOURCES.txt", legal)
    shutil.copy2(source/"Unicode-LICENSE.txt", legal)
    if platform == "W":
        shutil.copy2(source/"WebView2-LICENSE.txt", legal)
    for row in json.loads((source/"rust-notices.json").read_bytes()):
        if platform not in row["target"]:
            continue
        key = row["id"]
        dest = legal/key
        dest.mkdir()
        expected = dict(row["files"])
        if "external" in row:
            expected["LICENSE.upstream"] = row["external"]["sha256"]
        for name, checksum in expected.items():
            path = (Path(os.environ["FTM_LICENSE_CACHE"])/checksum if name == "LICENSE.upstream"
                    else registry/key/name)
            if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != checksum:
                raise ValueError(f"缺少已核验的许可原文 {key}/{name}。请核对依赖缓存和 --fetch-notices。")
            (dest/name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, dest/name)
        (dest/"来源.txt").write_text(key+"\n"+row["license"]+"\n"+row.get("external",{}).get("url","")+"\n",encoding="utf-8")


def zip_contents(folder, archive):
    with ZipFile(archive, "w", ZIP_DEFLATED, compresslevel=6, strict_timestamps=False) as z:
        for path in sorted(folder.rglob("*")):
            if path.is_symlink():
                raise ValueError("体验包不应含符号链接")
            if path.is_file():
                z.write(path, path.relative_to(folder))


def make(native, registry, output):
    binary = native/"ftm-review"
    verify_binary(binary)
    output.mkdir(parents=True, exist_ok=True)
    archive = output/(LABEL+".zip")
    with TemporaryDirectory(prefix="ftm-native-", dir=output) as tmp:
        work = Path(tmp)
        stage, market = work/LABEL, work/"market"
        stage.mkdir()
        resources = work/"resources"
        resources.mkdir()
        plugin = resources/"plugin"
        plugin_files(market).rename(plugin)
        (plugin/"run").unlink()
        manifest = plugin/".codex-plugin/plugin.json"
        info = json.loads(manifest.read_bytes())
        original_version = info["version"]
        info["version"] = VERSION
        write_json(manifest, info)
        config = plugin/".mcp.json"
        settings = json.loads(config.read_bytes())
        executable = f"/Applications/{APP}/Contents/MacOS/ftm-review"
        settings["mcpServers"]["history"].update(command=executable, args=["--mcp"])
        write_json(config, settings)
        hooks = plugin/"hooks/hooks.json"
        rules = json.loads(hooks.read_bytes())
        for event in rules["hooks"].values():
            event[0]["hooks"][0]["command"] = f'"{executable}" --hook'
        write_json(hooks, rules)
        page = plugin/"launcher.html"
        page.write_text(page.read_text(encoding="utf-8").replace(f'version: "{original_version}"', f'version: "{VERSION}"'), encoding="utf-8")
        shutil.copy2(market/".agents/plugins/marketplace.json", resources/"marketplace.json")
        desktop = resources/"antigravity"
        for file in ("plugin.json", "mcp_config.json", "hooks.json", "skills/task-history/SKILL.md"):
            (desktop/file).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(HERE.parent/"antigravity"/file, desktop/file)
        if json.loads((desktop/"plugin.json").read_bytes())["version"] != VERSION:
            raise ValueError("Antigravity 插件与应用版本不一致")
        (desktop/"assets").mkdir()
        shutil.copy2(ROOT/"reviewer/icons/icon.png", desktop/"assets/icon.png")
        # Keep notices inside the app and sign them along with the other resources.
        licenses(work, registry)
        zip_contents(work/"第三方说明", resources/"第三方说明.zip")
        checked = sorted(p for p in resources.rglob("*") if p.is_file())
        (resources/"校验清单.sha256").write_text("".join(
            f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.relative_to(resources).as_posix()}\n"
            for p in checked), encoding="utf-8")
        subprocess.run(["/bin/sh", ROOT/"reviewer/macos-app.sh", binary, stage, resources], check=True)
        zip_contents(stage, work/"payload.zip")
        (work/"payload.zip").replace(archive)
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        archive.with_suffix(".zip.sha256").write_text(f"{digest}  {archive.name}\n", encoding="utf-8")
    print(archive)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--native-dir", type=Path, required=True)
    parser.add_argument("--registry", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    make(args.native_dir.resolve(), args.registry.resolve(), args.output.resolve())
