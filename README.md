# Nēsos · River Meadow

A 50 × 50 metre walkable lighting and vegetation study for Windows ARM64. The [500 m island](https://github.com/rajofearth/Nesos/tree/66d5443) stays on main.

![River meadow in-engine capture](docs/river-meadow.png)

## Walk the bank

Use PowerShell from the project folder with Rust, the Windows SDK and Visual Studio ARM64 C++ tools installed.

~~~powershell
rustup target add aarch64-pc-windows-msvc
.\play.ps1
~~~

WASD moves, Shift sprints, the mouse looks around, F1 toggles diagnostics, F2 jumps to the pine grove, F3 returns to the river, and Esc exits. Use .\play.ps1 -Smoke for a HUD capture, .\verify.ps1 for tests and a capture, or .\play.ps1 -Release for an optimized build. The game requests 1920 × 1200. Check actual window dimensions in logs/.

## What to look for

Start on the low western bank. Watch a gust cross the sunlit grass, then move toward the water and look back through the shade. The river should stay legible against the wet stones. The trees nearest the player should be darker and sharper than the distant pines.

Grass grows in patches tied to moisture and ground noise. Each blade bends from a fixed root, changes colour along its length and reacts to the camera. A shared wind field moves the tips. Individual blades receive light and shadows but do not cast shadows. The camera sits 1.18 metres above the ground for this study.

The HUD counts nearby trunks with a point two metres above their base in the camera frustum. Occlusion can hide some. The distant ridge trees are separate geometry. The mirrored camera samples the scene at quarter width and height, skipping meadow grass and the water itself. It refreshes during camera movement and periodically at rest. Pine crowns sway and cast simplified shadows. The static shadow hulls do not follow individual needles.

![West grove](docs/grove.png)

Use the following from PowerShell to isolate major costs. The profiler temporarily changes effects. Do not use its peak FPS as a gameplay benchmark.

~~~powershell
cargo run --target aarch64-pc-windows-msvc -- --smoke --profile
python tools/profile.py
~~~

[Reference studies](docs/visual-studies.md) � [Original references](docs/world.md) � [Sources](docs/resources.md) � [Engineering goals](docs/engineering.md)

Future visual work includes denser ground cover on exposed banks, colour grading and improved foliage shaders. The debug Vulkan validation layer reports SPIR-V atomic memory semantics errors. The game runs on the test device but this needs investigation.
Stationary ARM64 debug samples with all default effects at 1920 × 1129 settled around 33 FPS on the river and 33–34 FPS in the grove. These are short captures on the Adreno X1-45.
