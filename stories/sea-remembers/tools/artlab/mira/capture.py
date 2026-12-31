"""Capture the same poses from the standalone Windows build for each revision."""
import argparse
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[3]
EXE = ROOT.parents[1] / "target/aarch64-pc-windows-msvc/release/artlab.exe"
VIEWS = {
    "front": "--angle 0.08 --rise 0 --distance 0.47",
    "three-quarter": "--angle -0.78 --distance 0.38 --rise 0.04 --smile",
    "profile": "--model artlab/mira/mira.glb --height 1.45 --z -0.065 --angle 100 --distance 0.0048 --rise 0",
    "figure": "--figure --angle -0.12 --smile",
    "close": "--distance 0.32 --height 1.467 --rise 0 --angle -0.18",
    "blink": "--angle 0.08 --rise 0 --distance 0.47 --phase 2.205",
    "look": "--angle 0.08 --rise 0 --distance 0.47 --phase 2.76 --smile",
    "dusk": "--light dusk --angle -0.26 --distance 0.55 --smile --phase 7.1",
    "back": "--model artlab/mira/mira.glb --figure --distance -2.3 --angle 0.12",
}


def capture(view, directory, exe=EXE, cwd=ROOT):
    args = VIEWS[view].split()
    if "--model" not in args:
        args = ["--together", "--focus", *args]
    directory.mkdir(exist_ok=True, parents=True)
    png = directory / (view + ".png")
    png.unlink(missing_ok=True)
    log = directory / (view + ".log")
    with log.open("w") as f:
        subprocess.run([str(exe), *args, "--out", str(png)], cwd=cwd,
                       env=dict(os.environ, WGPU_BACKEND="vulkan"),
                       stdout=f, stderr=subprocess.STDOUT, timeout=90, check=True)
    if " ERROR " in log.read_text(errors="replace") or png.stat().st_size < 30000:
        raise RuntimeError(f"Check {log}")
    print(png, flush=True)
    return png


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("views", nargs="*")
    parser.add_argument("--folder", default="mira-proof")
    args = parser.parse_args()
    for name in args.views or VIEWS:
        capture(name, ROOT / "target" / args.folder)
