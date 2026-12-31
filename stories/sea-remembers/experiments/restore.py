"""Restore optional study inputs from Git without overwriting local work."""
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
REVISION = "606fff148353b90a9bb6d15f564233309898d94d"
FILES = (
    "assets/artlab/mira/mira.glb",
    "tools/artlab/mira/mpfb/base.obj",
    "tools/artlab/mira/mpfb/weights.game_engine.json",
)


def restore(root=ROOT):
    for name in FILES:
        dest = root / name
        if dest.exists():
            print("Keeping", dest)
            continue
        data = subprocess.check_output(["git", "show", f"{REVISION}:{name}"], cwd=ROOT)
        dest.parent.mkdir(parents=True, exist_ok=True)
        with dest.open("xb") as handle:
            handle.write(data)
        print("Restored", dest)


if __name__ == "__main__":
    restore()
