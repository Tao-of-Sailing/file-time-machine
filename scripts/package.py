"""Developer build on Apple Silicon. Never registers or runs a plugin."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
WIN = "x86_64-pc-windows-gnullvm"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=["mac", "windows"])
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--fetch-notices", action="store_true",
                        help="Fetch missing upstream license texts only, verifying pinned hashes.")
    args = parser.parse_args()
    if sys.platform != "darwin" or os.uname().machine != "arm64":
        parser.error("当前打包脚本需在 Apple 芯片 Mac 上运行。")
    windows = args.platform == "windows"
    config = Path(__file__).with_name("build.local.json")
    options = json.loads(config.read_bytes()) if config.exists() else {}
    env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1")
    dest = args.output.resolve()
    if dest.exists() and any(dest.iterdir()):
        parser.error("请指定新的输出目录，避免覆盖已有包。")
    cargo = Path(env.get("CARGO_HOME", Path.home()/".cargo"))
    target = Path(env.get("CARGO_TARGET_DIR", ROOT/"target")).resolve()
    env["CARGO_TARGET_DIR"] = str(target)
    env["FTM_LICENSE_CACHE"] = str(target/"notice-cache")
    registry = options.get("registry")
    if not registry:
        matches = list((cargo/"registry/src").glob("index.crates.io-*"))
        if len(matches) != 1:
            parser.error("先下载目标依赖，或在 build.local.json 指定 Cargo 源缓存子目录。")
        registry = matches[0]
    flags = [f"--remap-path-prefix={p}={prefix}" for p, prefix in
             [(Path.home(), "/local"), (ROOT, "/project"), (target, "/target"),
              (cargo.resolve(), "/cargo"), (Path(registry).expanduser().resolve(), "/registry")]]
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags + ["-Cstrip=symbols"])
    command = ["cargo", "build", "--manifest-path", "reviewer/Cargo.toml", "--locked", "--offline", "--release", "-j5"]
    native = target
    if windows:
        if options.get("llvm_mingw_bin"):
            env["PATH"] = str(Path(options["llvm_mingw_bin"]).expanduser().resolve()) + os.pathsep + env["PATH"]
        for tool in ("clang", "clang++", "ar", "windres"):
            if not shutil.which("x86_64-w64-mingw32-" + tool, path=env["PATH"]):
                parser.error("需在 PATH 或 build.local.json 指定 LLVM-MinGW 工具目录。")
        env["CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER"] = "x86_64-w64-mingw32-clang"
        for key, tool in [("CC","clang"),("CXX","clang++"),("AR","ar"),("RC","windres")]:
            env[key + "_" + WIN.replace("-", "_")] = "x86_64-w64-mingw32-" + tool
        command.extend(["--target", WIN])
        native = target/WIN
    if args.fetch_notices:
        cache = Path(env["FTM_LICENSE_CACHE"])
        cache.mkdir(parents=True, exist_ok=True)
        for row in json.loads((ROOT/"third_party/rust-notices.json").read_bytes()):
            if "external" not in row or ("W" if windows else "M") not in row["target"]:
                continue
            item = row["external"]
            path = cache/item["sha256"]
            if not path.exists():
                raw = subprocess.check_output(["curl", "-fsSL", "--proto", "=https", "--max-time", "30", item["url"]])
                if hashlib.sha256(raw).hexdigest() != item["sha256"]:
                    raise ValueError("许可校验失败 " + row["id"])
                path.write_bytes(raw)
    subprocess.run(command, check=True, cwd=ROOT, env=env)
    script = "windows_preview/single.py" if windows else "mac_preview/build_native.py"
    subprocess.run([sys.executable, ROOT/"integrations"/script, "--native-dir", native/"release",
                    "--registry", Path(registry).expanduser().resolve(), "--output", dest],
                   cwd=ROOT, env=env, check=True)


if __name__ == "__main__":
    main()
