"""Stage only the static playtest for Vercel, compressing the large WASM file."""
import gzip
from pathlib import Path
import shutil
import sys
import zipfile

root = Path(__file__).resolve().parents[1]
out = Path(sys.argv[1]) / "public"
out.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile(root / "target/nesos-web.zip") as archive:
    for entry in archive.namelist():
        if entry == "downs_bg.wasm":
            with archive.open(entry) as source, gzip.open(out / "game.bin", "wb", compresslevel=6) as dest:
                shutil.copyfileobj(source, dest)
        else:
            archive.extract(entry, out)
page = out / "index.html"
html = (root / "web/index.html").read_text(encoding="utf-8")
original = "WebAssembly.compileStreaming(fetch('./downs_bg.wasm'))"
assert original in html
html = html.replace(original, """WebAssembly.compileStreaming(fetch('./game.bin').then(response => {
      if (!response.ok) throw Error('Game download failed')
      return new Response(response.body.pipeThrough(new DecompressionStream('gzip')), {
        headers: {'Content-Type': 'application/wasm'}
      })
    }))""")
html = html.replace("<title>", '<meta name="robots" content="noindex,nofollow"><title>')
page.write_text(html, encoding="utf-8")
