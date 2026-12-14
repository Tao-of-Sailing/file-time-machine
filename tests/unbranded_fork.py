"""Verify that a modified public fork with replaced neutral brand assets passes verify.py --unbranded."""
import base64
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]


def main():
    with TemporaryDirectory(prefix="ftm-unbranded-") as tmp:
        fork = Path(tmp) / "fork"
        shutil.copytree(ROOT, fork, ignore=shutil.ignore_patterns(".git", "target", "__pycache__"))
        unbranded = fork / "third_party/unbranded"
        for name in ("icon.png", "icon.icns", "icon.ico"):
            shutil.copy2(unbranded / name, fork / "reviewer/icons" / name)
        shutil.copy2(unbranded / "icon.png", fork / "integrations/antigravity/assets/icon.png")
        neutral_svg = (unbranded / "signature-neutral.svg").read_bytes()
        (fork / "reviewer/web/signature-primary.svg").write_bytes(neutral_svg)
        neutral_b64 = base64.b64encode(neutral_svg).decode("ascii")
        panel = fork / "integrations/file-time-machine/launcher.html"
        html = panel.read_text(encoding="utf-8")
        replaced, count = re.subn(
            r"data:image/svg\+xml;base64,[A-Za-z0-9+/=]+",
            "data:image/svg+xml;base64," + neutral_b64,
            html,
        )
        assert count >= 2, f"expected >=2 inline SVG seals in launcher.html, got {count}"
        panel.write_text(replaced, encoding="utf-8")

        # Official verify must FAIL on an unbranded fork (official seal check still strict)
        official = subprocess.run([sys.executable, "-B", "scripts/verify.py"], cwd=fork,
                                  capture_output=True, text=True)
        assert official.returncode != 0, "official verify.py should reject replaced brand assets"

        # Unbranded verify must PASS cleanly
        res = subprocess.run([sys.executable, "-B", "scripts/verify.py", "--unbranded"], cwd=fork,
                             capture_output=True, text=True)
        assert res.returncode == 0, f"verify.py --unbranded failed:\n{res.stdout}\n{res.stderr}"
        print("PASS unbranded fork verification:", res.stdout.strip().splitlines()[0])


if __name__ == "__main__":
    main()
