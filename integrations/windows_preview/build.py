"""PE validation and imports for the Windows single-file packager."""
from pathlib import Path
import struct
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE.parent))
from mac_preview.build_native import licenses


def verify_binary(path):
    data = path.read_bytes()
    if data[:2] != b"MZ" or len(data) < 64:
        raise ValueError(f"{path.name} 不是 Windows 可执行文件")
    offset, = struct.unpack_from("<I", data, 0x3c)
    if data[offset:offset+6] != b"PE\0\0d\x86" or data[offset+24:offset+26] != b"\x0b\x02":
        raise ValueError(f"{path.name} 不是 Windows x64 PE32+")
    for location in (str(ROOT), str(Path.home())):
        if any(location.encode(codec) in data for codec in ("utf-8", "utf-16le")):
            raise ValueError(f"{path.name} 含有开发机路径，请按发布口径重建。")
