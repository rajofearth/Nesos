"""Exercise the packaged game in an isolated Chromium session with Playwright."""
import argparse
import sys
sys.stdout.reconfigure(errors="replace")
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import threading
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1] / "target"
parser = argparse.ArgumentParser()
parser.add_argument("--channel", default="chromium")
parser.add_argument("--executable")
parser.add_argument("--url")
parser.add_argument("--dpr", type=float, default=1)
parser.add_argument("--test-webgpu", action="store_true")
args = parser.parse_args()
server = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=root / "site"))
threading.Thread(target=server.serve_forever, daemon=True).start()
url = args.url or f"http://127.0.0.1:{server.server_port}/"
with sync_playwright() as p:
    flags = ["--enable-unsafe-webgpu"] if args.test_webgpu else []
    browser = p.chromium.launch(channel=None if args.executable else args.channel, executable_path=args.executable, args=flags)
    page = browser.new_page()
    page.add_init_script("Object.defineProperty(navigator,'gpu',{value:undefined})")
    page.goto(url)
    page.get_by_text("WebGPU is unavailable", exact=False).wait_for()
    page.close()
    page = browser.new_page(device_scale_factor=args.dpr, viewport={"width": 960, "height": 600})
    errors = []
    def report(message):
        print(message, flush=True)
        if "Using exceptions for control flow" not in message:
            errors.append(message)
    page.on("pageerror", lambda e: report(str(e)))
    page.on("console", lambda m: report(m.text) if m.type == "error" or "is invalid due to" in m.text else print(m.text, flush=True))
    page.on("response", lambda r: report(r.url) if r.status >= 400 else None)
    page.add_init_script(r"""
      const create = GPUDevice.prototype.createShaderModule
      GPUDevice.prototype.createShaderModule = function(desc) {
        const shader = create.call(this, desc)
        shader.getCompilationInfo().then(info => {
          for (const m of info.messages) if (m.type === "error")
            console.error(m.message, desc.code.split("\n")[m.lineNum-1])
        })
        return shader
      }
      window.contexts = []
      window.AudioContext = class extends AudioContext {
        constructor(...args) { super(...args); contexts.push(this) }
      }
      window.framesDrawn = 0
      const submit = GPUCanvasContext.prototype.getCurrentTexture
      GPUCanvasContext.prototype.getCurrentTexture = function(...args) {
        if(this.canvas===document.querySelector("#game")) framesDrawn++
        return submit.apply(this,args)
      }
    """)
    page.goto(url)
    page.get_by_text("Enter the island").click(timeout=90000)
    page.wait_for_function("document.querySelector('main').hidden", timeout=180000)
    def advance():
        page.wait_for_function("n => framesDrawn >= n", arg=page.evaluate("framesDrawn")+3, timeout=120000)
    page.wait_for_load_state("networkidle", timeout=90000)
    page.wait_for_timeout(7000)
    advance()
    print(page.evaluate("[game.width,game.height,framesDrawn,contexts.map(c=>c.state)]"))
    assert page.evaluate("game.width === 1280 && game.height === 800")
    assert page.evaluate("contexts.some(c=>c.state==='running')")
    for key, name in [("2","river"),("4","grove"),("6","coast"),("Escape","menu")]:
        page.keyboard.down(key)
        advance()
        page.keyboard.up(key)
        if key != "Escape":
            page.wait_for_timeout(1800)
            print(name, 'canvas frames/s', page.evaluate("async()=>{let a=performance.now(),n=framesDrawn;await new Promise(r=>setTimeout(r,4000));return (framesDrawn-n)*1000/(performance.now()-a)}"),flush=True)
        page.screenshot(path=root / f"{name}.png", timeout=90000)
        print(name, flush=True)
    page.keyboard.press("Escape")
    page.keyboard.down("w")
    page.mouse.move(400,300)
    page.mouse.down()
    page.mouse.move(550,320)
    advance()
    page.mouse.up()
    page.keyboard.up("w")
    page.screenshot(path=root / "walk.png", timeout=90000)
    assert page.evaluate("document.querySelector('main').hidden")
    browser.close()
    assert not errors, errors[:3]
