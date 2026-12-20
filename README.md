# Nēsos

A first-person exploration and building game for Windows ARM64. [Νῆσος](https://atlas.perseus.tufts.edu/dictionaries/entry/urn%3Acite2%3Ascaife-viewer%3Adictionaries.v1%3Alsj-n70768/) means island in ancient Greek.

The first experiment is a 500 × 500 m coastal forest. Walk inland from the wreckage and follow the water. The full game should make you want to live here long before you feel safe here.

## Run on Windows

Install Rust, Visual Studio C++ ARM64 build tools and the Windows SDK. From the repository root in PowerShell run

~~~powershell
rustup target add aarch64-pc-windows-msvc
$env:WGPU_BACKEND = "vulkan"
cargo run --locked --target aarch64-pc-windows-msvc --release
~~~

For a quicker development build run `.\play.ps1`, or `.\play.ps1 -Smoke` for an unattended launch check. Use WASD to walk, either Shift to sprint, the mouse to look and Esc to quit. Add `-- --smoke` to capture the opening view and exit automatically. Keep assets beside the working project when running through Cargo. Logs stay local.

## Field notes

- [Opening](docs/opening.md)
- [World, art direction and the original reference images](docs/world.md)
- [Rendering plan, hardware budget and measurement](docs/engineering.md)
- [Tools and research links](docs/resources.md)

This is an early procedural prototype. Building, people, wildlife, the mimic, weather, a full day cycle and the arrival sequence are future milestones. No survival stats are decided. The images below are targets supplied by the creator.

![Target forest at sunrise](docs/references/valley.png)

## Prototype capture

![Native ARM64 debug capture](docs/shoreline-prototype.png)

This is the rendered shoreline, separate from the reference above. The stationary Vulkan debug run measured about 6 FPS at 1920 × 1200 on the X1-45 with 1,458 trees generated. No sustained release benchmark yet. Run .\verify.ps1 for terrain tests and an automated capture.
