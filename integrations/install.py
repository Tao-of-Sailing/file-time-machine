"""生成打包用的插件模板，不读写客户端配置。"""
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[1]
NAME = "file-time-machine"
MARKET = "file-time-machine-local"
SOURCE = ROOT / "integrations" / NAME


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def plugin_files(market, install_dir=None):
    plugin = market / "plugins" / NAME
    plugin.mkdir(parents=True)
    for name in ("hooks/hooks.json", "launcher.html", "run", "skills/task-history/SKILL.md"):
        target = plugin / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(SOURCE / name, target)
    # Codex 本机格式允许工具继承聊天目录。启动命令始终指向受控的版本目录。
    config = json.loads((SOURCE/"mcp.json").read_text())
    server = config["mcpServers"]["history"]
    server.pop("cwd")
    server["command"] = str((install_dir or plugin).resolve() / "run")
    write_json(plugin/".mcp.json", {"mcpServers": config["mcpServers"]})
    manifest = json.loads((SOURCE/"plugin.json").read_text())
    compatibility = {k: manifest[k] for k in ("name","version","description","author")}
    compatibility.update(interface=manifest["extensions"]["com.openai"]["interface"],
                         skills="./skills/", mcpServers="./.mcp.json", hooks="./hooks/hooks.json")
    write_json(plugin/".codex-plugin/plugin.json", compatibility)
    write_json(market/".agents/plugins/marketplace.json", dict(name=MARKET,
               interface=dict(displayName="文件时光机 · 本机"), plugins=[dict(name=NAME,
               source=dict(source="local", path=f"./plugins/{NAME}"),
               policy=dict(installation="AVAILABLE", authentication="ON_INSTALL"), category="Productivity")]))
    return plugin
