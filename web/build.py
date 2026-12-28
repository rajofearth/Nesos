"""Build a private, self-contained static site. Run from any directory with Python 3.11+."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "target"
WASM = "wasm32-unknown-unknown"
ASSETS = [
    "Male_Adult_05.glb", "grip05.glb", "torch.glb", "grass_ground.png", "forest_ground_04.png",
    "forest_leaves_03.png", "river_pebbles.png", "rock_face_03.png",
    "copse.png", "bark_brown_02.png", "birch_bark.png", "alder_bark.png",
    "maple_bark.png", "pine_bark.png", "brook.ogg", "breeze.ogg",
    "canopy.ogg", "surf.ogg", "rocks/boulder_01/stone.gltf",
    "rocks/boulder_01/stone.bin", "rocks/boulder_01/textures/*.png",
    "rocks/fern_02/fern_02.*", "rocks/fern_02/textures/*.png",
    "wildlife/*.glb", "downs_*.wgsl",
]


def build():
    os.chdir(ROOT)
    cli = os.environ.get("WASM_BINDGEN", "wasm-bindgen")
    packages = tomllib.loads(Path("Cargo.lock").read_text())["package"]
    version = next(p["version"] for p in packages if p["name"] == "wasm-bindgen")
    if subprocess.check_output([cli, "--version"], text=True).strip().split()[-1] != version:
        raise SystemExit(f"Install wasm-bindgen-cli {version}")
    subprocess.run(["cargo", "build", "--locked", "--profile", "web", "--target", WASM,
                    "--target-dir", TARGET, "--bin", "downs"], check=True)
    with tempfile.TemporaryDirectory(dir=TARGET) as tmp:
        site = Path(tmp)
        subprocess.run([cli, "--target", "web", "--no-typescript", "--out-dir", site,
                        TARGET / WASM / "web/downs.wasm"], check=True)
        shutil.copy("web/index.html", site)
        shutil.copy("docs/Rocketbox-LICENSE.md", site)
        for pattern in ASSETS:
            files = list(Path("assets").glob(pattern))
            if not files:
                raise FileNotFoundError(pattern)
            for src in files:
                dst = site / src
                dst.parent.mkdir(parents=True, exist_ok=True)
                if src.name in {"forest_ground_04.png", "rock_face_03.png", "bark_brown_02.png"}:
                    subprocess.run(["ffmpeg", "-loglevel", "error", "-i", src, "-vf",
                                    "scale=1024:-1:flags=lanczos", "-frames:v", "1", dst], check=True)
                else:
                    shutil.copy(src, dst)
        archive = shutil.make_archive(str(TARGET / "nesos-web"), "zip", site)
        shutil.copytree(site, TARGET / "site", dirs_exist_ok=True)
        print(archive)


if __name__ == "__main__":
    build()
