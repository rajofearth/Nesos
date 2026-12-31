"""Package a built Downs checkpoint from tracked assets and verify the archive."""
import hashlib
import pathlib
import subprocess
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[1]


def pack(arch):
    target = {"arm64": "aarch64", "x64": "x86_64"}[arch]
    exe = ROOT.parents[1] / "target" / f"{target}-pc-windows-msvc" / "release" / "downs.exe"
    version = (ROOT / "Cargo.toml").read_text().split('version = "', 1)[1].split('"', 1)[0]
    notes = f"docs/releases/v{version}.md"
    paths = subprocess.check_output(
        ["git", "ls-files", "-z", "assets", "docs/third-party", "docs/Rocketbox-LICENSE.md", notes],
        cwd=ROOT,
    ).decode().strip("\0").split("\0")
    if notes not in paths or "assets/survey_island.png" not in paths:
        raise SystemExit("Missing release notes or baked survey")
    out = ROOT.parents[1] / "target" / f"Nesos-Downs-{version}-win-{arch}.zip"
    with zipfile.ZipFile(out, "x", zipfile.ZIP_DEFLATED, compresslevel=5) as archive:
        archive.write(exe, "downs.exe")
        for name in paths:
            archive.write(ROOT / name, name)
    with zipfile.ZipFile(out) as archive:
        damaged = archive.testzip()
        if damaged:
            raise RuntimeError(f"CRC mismatch for {damaged}")
        if hashlib.sha256(archive.read("downs.exe")).digest() != hashlib.sha256(exe.read_bytes()).digest():
            raise RuntimeError("Executable changed during packaging")
    print(hashlib.sha256(out.read_bytes()).hexdigest(), out.name)


if __name__ == "__main__":
    pack(sys.argv[1])
