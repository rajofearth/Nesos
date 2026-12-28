# Nēsos | Three Clicks

[Windows playtest](https://github.com/rajofearth/Nesos/releases/tag/v0.7.0-alpha.2) | [Controls and notes](docs/releases/v0.7.0-alpha.2.md)

Run `cargo run --release --bin downs`. Choose a character in **Esc > World**, press **V** to see them, **J** for the map and **E** to interact. Start at the first aid kit in the meadow.

![Island relief surveyed at 10 m intervals](assets/survey_island.png)

Regenerate maps with `cargo test --release --bin downs bake_survey -- --ignored --nocapture`. Rebuild the rescue props with `tools/import-rescue.ps1` in PowerShell 7, then `blender --background --python tools/bake_rescue.py` and `python tools/pack_rescue.py` with Pillow installed.

## Previous builds

### Nēsos 0.4.0 · Crossing

[Windows x64](https://github.com/rajofearth/Nesos/releases/download/v0.4.0/Nesos-0.4.0-x64.exe) · [Windows ARM64](https://github.com/rajofearth/Nesos/releases/download/v0.4.0/Nesos-0.4.0-ARM64.exe) · [Release notes and test route](docs/releases/v0.4.0.md)

Use x64 on Intel and AMD Windows PCs, including those with NVIDIA GPUs. Use ARM64 on Snapdragon. Both require Vulkan. Each standalone executable extracts the same assets to %LOCALAPPDATA%/Nesos/0.4.0.

WASD walks, Shift sprints and the mouse looks around. Esc opens Settings through the pause menu. F1 cycles the HUD, F2 visits the grove, F3 returns home, F11 toggles fullscreen, F4 cycles display modes and F5 visits the bend. The game captures its own window automatically and writes a ZIP to %LOCALAPPDATA%/Nesos/logs when you quit normally.

[Rendering notes and voxel experiment](docs/rendering-study.md)

## Current view

The development build starts in first person. Press F to toggle the flashlight. A reminder appears for seven seconds at dusk. Press V to switch views and C to cycle through three animated [Microsoft Rocketbox](https://github.com/microsoft/Microsoft-Rocketbox) hikers. The camera pulls forward near trees and terrain. The [MIT notice](docs/Rocketbox-LICENSE.md) ships with the portable build. The published 0.4.0 binaries still use first person only.

## Rolling Downs study

From the repository root run `cargo run --locked --release --bin downs --target aarch64-pc-windows-msvc` on Windows ARM64. Set `$env:BEVY_ASSET_ROOT = (Get-Location).Path` first. The scene loads files from the checkout. Use `-- --open` to leave out the trees.

WASD moves, Shift sprints and the mouse looks around. Press 1 for the overlook, 2 for the bank, 3 for the ridge or 4 for the grove. G changes wind, T toggles sunset, V toggles VSync, F1 expands the performance readout and Escape quits. For a repeatable capture, append `-- --smoke --grove --out grove.png`. See [the study notes](docs/releases/unreleased.md#wooded-downs) for details.

## Build and test

The published binaries use the firstone feature. For matching builds, follow the [local art import steps](docs/rendering-study.md#building-with-firstone). For the procedural fallback, use the command below.

Run cargo build --locked --release --features portable --target x86_64-pc-windows-msvc or use aarch64-pc-windows-msvc for ARM64. The portable executable accepts --smoke with --wild, --slope, --menu, --reach or --roam. Add --noon, --sunset or --ultra for comparisons.

[Forest profiling](docs/forest-study.md) · [Firstone study](docs/upper-reach.md)

## Earlier builds


[Download Wildwater for Windows ARM64](https://github.com/rajofearth/Nesos/releases/download/v0.2.0-wildwater/Nesos-Wildwater-ARM64.exe) · [Original bounded meadow](https://github.com/rajofearth/Nesos/releases/tag/v0.1.0-meadow)

The single unsigned executable needs Vulkan. It extracts its assets to %LOCALAPPDATA%\Nesos\0.2.0. Logs and the visited tile journal live under %LOCALAPPDATA%\Nesos. Smoke tests leave the journal untouched.

![River meadow in the exploration build](docs/wildwater.png)

WASD walks, Shift sprints and the mouse looks around. F1 cycles FPS, full diagnostics and hidden. F2 takes you to the grove and F3 returns to the river. F4 toggles the requested window size between 1280 × 800 and 1920 × 1200. Windows may constrain the larger window. F5 visits the upper river. Quit from the pause menu.

## Exploring

Walk west past the original grove or follow the water south. The central meadow remains resident. Around it, 28.8 m tiles load nearest first. The game keeps a 7 × 7 neighborhood with up to two background generation tasks and admits one finished tile per frame. The HUD shows loaded outer tiles, explored tiles and pending workers. The tree count covers loaded trunks, including ones hidden behind other trees.

The fixed landscape function and seed 710239 reproduce terrain and pines on return. The journal saves which tiles were entered, including across launches. Each launch starts at the river. This version does not save player position or terrain edits. Outer terrain is simpler than the hand-dressed meadow. The streaming radius, floating point precision and generation speed limit extreme travel.

## Build and check

Use Rust with the Windows ARM64 target and Visual Studio ARM64 C++ tools.

~~~powershell
cargo test --locked --target aarch64-pc-windows-msvc
cargo build --locked --release --features portable --target aarch64-pc-windows-msvc
~~~

Run the executable with --smoke for a stationary capture, --smoke --reach for the outer river, --smoke --native for the larger window, or --smoke --roam for a 145 m outbound and return test. The --profile mode temporarily disables effects and is unsuitable for quoting gameplay FPS.

[References](docs/visual-studies.md) · [Asset sources](docs/resources.md) · [Opening](docs/opening.md)

![Streamed outer hills](docs/outer-forest.png)

On the Snapdragon X Plus X1P-42-100 with Adreno X1-45 the stationary river view measured a median 31 FPS at 1920 × 1129 and 49 FPS at 1280 × 800. These were short release runs using the one-second HUD samples after the first eight samples. The automated route reached x = -152 and returned to x = -7. The 60 FPS goal remains open.
