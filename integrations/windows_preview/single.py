"""Build a single x64 Windows download using the release reviewer's exact PE resources."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import tomllib
from zipfile import ZipFile, ZIP_DEFLATED

from build import HERE, ROOT, licenses, verify_binary

VERSION = json.loads((ROOT/"reviewer/tauri.windows.conf.json").read_text(encoding="utf-8"))["version"]
APP = "文件时光机.exe"


def verify_resources(file):
    """Check the actual PE resource section, not strings in the embedded application."""
    data = file.read_bytes()
    header, = struct.unpack_from("<I", data, 60)
    if struct.unpack_from("<H", data, header+24+68)[0] != 2:
        raise ValueError("Windows 入口应使用 GUI 子系统")
    sections = header + 24 + struct.unpack_from("<H", data, header+20)[0]
    for i in range(struct.unpack_from("<H", data, header+6)[0]):
        offset = sections + 40*i
        if data[offset:offset+8].rstrip(b"\0") == b".rsrc":
            size, start = struct.unpack_from("<II", data, offset+16)
            resources = data[start:start+size]
            break
    else:
        raise ValueError("缺少 Windows 应用资源")
    if resources.count("文件时光机".encode("utf-16le")) < 2 or VERSION.encode("utf-16le") not in resources:
        raise ValueError("Windows 中文产品名、文件说明或版本异常")
    icon = (ROOT/"reviewer/icons/icon.ico").read_bytes()
    sizes = []
    for i in range(struct.unpack_from("<H", icon, 4)[0]):
        width, height, _, _, _, bits, length, offset = struct.unpack_from("<BBBBHHII", icon, 6+16*i)
        if width != height or bits != 32 or icon[offset:offset+length] not in resources:
            raise ValueError("PE 图标与品牌 ICO 不符")
        sizes.append(width or 256)
    if not {16, 24, 32, 48, 64, 128, 256}.issubset(sizes):
        raise ValueError("缺少 Windows 多倍率图标")
    print(file.name, "GUI x64 文件时光机", VERSION, "图标", sizes)


def package_download(exe):
    archive = exe.parent.with_name(exe.parent.name + ".zip")
    with ZipFile(archive, "w", ZIP_DEFLATED) as z:
        z.write(exe, APP)
    with ZipFile(archive) as z:
        if z.namelist() != [APP] or z.read(APP) != exe.read_bytes():
            raise ValueError("Windows 下载包未完整保留单个应用")
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    archive.with_suffix(".zip.sha256").write_text(f"{digest}  {archive.name}\n", encoding="utf-8")
    print(archive, digest)


def make(native, registry, output):
    reviewer = native/"ftm-review.exe"
    lock = tomllib.loads((ROOT/"reviewer/Cargo.lock").read_text(encoding="utf-8"))
    sdk = next(item for item in lock["package"] if item["name"]=="webview2-com-sys")
    loader = registry/f"webview2-com-sys-{sdk['version']}/x64/WebView2Loader.dll"
    for file in (reviewer,loader):
        verify_binary(file)
    if hashlib.sha256(loader.read_bytes()).hexdigest() != "86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5":
        raise ValueError("请重新核实 WebView2 Loader 的版本、许可和校验值。")
    verify_resources(reviewer)
    resources = [rc.with_suffix(".lib") for rc in native.glob("build/ftm-review/*/out/resource.rc")
                 if VERSION in rc.read_text(encoding="utf-8")]
    if not resources:
        raise ValueError("请先构建当前版本 Windows 原生审阅器与图标资源。")
    dest = output/("文件时光机-Windows-x64-"+VERSION)
    dest.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output) as tmp:
        stage=Path(tmp)
        licenses(stage,registry,"W")
        legal=stage/"第三方说明"
        (legal/"Microsoft WebView2 Loader.txt").write_text(
            f"Microsoft Edge WebView2 SDK, WebView2Loader.dll x64, webview2-com-sys {sdk['version']}\n"
            "https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution\n",encoding="utf-8")
        notices=stage/"第三方说明.zip"
        with ZipFile(notices,"w",ZIP_DEFLATED) as z:
            for path in sorted(legal.rglob("*")):
                if path.is_file():
                    z.writestr(path.relative_to(legal).as_posix(),path.read_bytes())
        with ZipFile(notices) as z:
            required = {"LICENSE", "NOTICE", "BRAND_POLICY.md", "ASSET_PROVENANCE.md",
                        "THIRD_PARTY_NOTICES.md", "MPL-2.0-SOURCES.txt", "Unicode-LICENSE.txt", "WebView2-LICENSE.txt"}
            if not required.issubset(set(z.namelist())):
                raise ValueError("Windows 许可包缺少项目级许可或 MPL 清单")
        exe=stage/APP
        subprocess.run(["rustc","--edition","2021","--target","x86_64-pc-windows-gnullvm",
            "-C","opt-level=s","-C","strip=symbols","-C","linker=x86_64-w64-mingw32-clang",
            "-C",f"link-arg={max(resources,key=lambda p:p.stat().st_mtime)}",
            "--remap-path-prefix",f"{Path.home()}=/local",str(HERE/"launcher.rs"),"-o",str(exe)],
            env=dict(os.environ,FTM_APP=str(reviewer),FTM_LOADER=str(loader),FTM_NOTICES=str(notices)),check=True)
        verify_binary(exe)
        verify_resources(exe)
        data=exe.read_bytes()
        for file in (reviewer,loader,notices):
            if file.read_bytes() not in data:
                raise ValueError(f"缺少内嵌文件 {file.name}")
        shutil.copyfile(exe,dest/APP)
    digest=hashlib.sha256(data).hexdigest()
    (output/(dest.name+".sha256")).write_text(f"{digest}  {APP}\n",encoding="utf-8")
    print(dest/APP,digest)
    package_download(dest/APP)


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    for arg in ("native-dir","registry","output"):
        parser.add_argument("--"+arg,type=Path,required=True)
    opts=parser.parse_args()
    make(opts.native_dir.resolve(),opts.registry.resolve(),opts.output.resolve())
