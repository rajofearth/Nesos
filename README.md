# Nēsos · River Meadow

A 50 × 50 metre walkable lighting and vegetation study for Windows ARM64. The [500 m island](https://github.com/rajofearth/Nesos/tree/66d5443) stays on main.

![River meadow in-engine capture](docs/river-meadow.png)

## Walk the bank

Use PowerShell from the project folder with Rust, the Windows SDK and Visual Studio ARM64 C++ tools installed.

~~~powershell
rustup target add aarch64-pc-windows-msvc
.\play.ps1
~~~

WASD moves, Shift sprints, the mouse looks around, F1 hides the diagnostics, and Esc exits. Use .\play.ps1 -Smoke for a clean capture, .\verify.ps1 for tests and a capture, or .\play.ps1 -Release for an optimized build. The game requests 1920 × 1200. Check actual window dimensions in logs/.

## What to look for

Start on the low western bank. Watch a gust cross the sunlit grass, then move toward the water and look back through the shade. The river should stay legible against the wet stones. The trees nearest the player should be darker and sharper than the distant pines.

Grass grows in patches tied to moisture and ground noise. Each blade bends from a fixed root, changes colour along its length and reacts to the camera. A shared wind field moves the tips. Individual blades receive light and shadows but do not cast shadows. The camera sits 1.18 metres above the ground for this study.

The banks and near trees are geometry. The distant forest uses a panorama. Water samples that panorama with distorted normals and a canopy approximation, so it cannot mirror individual nearby trees. The surf loop is still placeholder audio. This branch tests visual quality before performance tuning.

[Original references](docs/world.md) · [Asset sources](docs/resources.md) · [Island engineering goals](docs/engineering.md) · [Opening](docs/opening.md)
The accompanying stationary ARM64 debug capture measured 5 FPS at 1920 × 1129 on Adreno X1-45 with 148 trees, 4× MSAA and 40 volumetric steps. Both terrain tests and the capture check passed. Vulkan validation still reports SPIR-V memory semantics warnings. No release benchmark yet.
