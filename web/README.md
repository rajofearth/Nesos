# Nēsos web playtest

Use a desktop WebGPU browser with hardware acceleration. On Mac, try current Chrome first.
Open the HTTPS link and click **Enter the island** to start audio. The first load downloads
the game, textures and models. Give the shaders a moment to appear.

Drag to look, WASD to move, Shift to run, Space to jump, V for third person, P for a
scenic walk, M to mute and Esc for settings. Press 1 for the overlook, 2 for the river,
4 for the grove or 6 for the coast. The browser controls fullscreen. Settings reset on reload.

## Share privately

Use the contents of **target/nesos-web.zip**. Extract them into a new directory on an
access-controlled HTTPS static host. Give the friend access to the whole directory.
Keep index.html, downs.js, downs_bg.wasm, the license and assets together. Share the
directory URL with a trailing slash. Never put the private assets on a public host
without permission. Anyone with access can download them.

Serve .wasm as application/wasm and .js as text/javascript. Allow static requests for
.wgsl, .gltf, .glb, .bin, .png and .ogg. Preserve case. Disable SPA rewrites that
return HTML for missing files. Enable Brotli or gzip for WASM and text where supported.
No cross-origin isolation or special server code is required. Replace the entire
directory on updates to avoid mixing builds.

For a local test, extract the zip, run `python3 -m http.server 8000 --bind 127.0.0.1`
in that directory, then open http://localhost:8000/. Opening index.html directly will fail.

## Rebuild

Install Rust, Python 3.11+, FFmpeg on PATH and the wasm-bindgen CLI version in Cargo.lock.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
python web/build.py
```

Set WASM_BINDGEN to the executable path to use a prebuilt CLI. The build uses the
same downs binary and a WebGPU-only Bevy feature set. It keeps the HUD at 1280×800 and starts with an 800×500
3D view and less distant grass on the Performance preset. The build reduces three 2048px textures to 1024px in the bundle.
Native builds keep their existing assets, settings and rendering backends.

## Browser check

Install Python Playwright, then run `python web/smoke.py --channel chrome` or pass
`--executable` with a Chromium browser path. Add `--dpr 2` to simulate a high-density display. The test serves target/site on loopback,
checks the unsupported-browser message, launches the game and saves screenshots
under target. Inspect them for missing terrain, foliage, water or HUD. The audio
check verifies a running context. Listen separately for wind, water and mute.
`--test-webgpu` enables the experimental Chromium WebGPU override only in an isolated
test profile. Do not require that flag from players.

## Vercel

After building, run `python web/stage.py target/vercel-playtest` in the repo.
Use a dedicated staging folder. Deploy that folder with Vercel's static
`public` output. The launcher decompresses game.bin in the browser.
The link is public to anyone who has it. The noindex tag only discourages search indexing.

Test a deployment with `python web/smoke.py --channel chrome --url https://your-site/`.
The test samples WebGPU canvas texture requests for four seconds per view.
This estimates game frame rate and cannot measure monitor presentation or Mac performance.
Check the coast screenshot after switching from the grove for misplaced grass.
