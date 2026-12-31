# Art lab 01

[Art bible](../art-bible.md) · [Mira references](../../../tools/artlab/mira/README.md) · [Day](sun.png) · [Standard](plain.png) · [Shade](shade.png) · [Dusk](dusk.png) · [Ceramic](ceramic.png)

Isolated Bevy 0.17 forward renderer. Run from the `stories/sea-remembers` folder. Cargo builds the lab separately from Downs. Checked on Windows ARM64 with Vulkan. The static meshes are included. To rebuild, run python tools/artlab/house/build_house.py with numpy and trimesh installed and python tools/artlab/jug.py with Python 3. The models are authored by scripts. Neither is a finished production asset.

~~~powershell
$env:WGPU_BACKEND='vulkan'
cargo build --release --locked --target aarch64-pc-windows-msvc --bin artlab
$lab='./../../target/aarch64-pc-windows-msvc/release/artlab.exe'
$view=@('--distance','12.8','--height','3.67','--rise','0.1','--angle','-0.29')
& $lab @view --out target/sun.png
& $lab @view --plain --out target/plain.png
& $lab @view --light shade --out target/shade.png
& $lab @view --light dusk --out target/dusk.png
& $lab --model artlab/jug.glb --height 0.16 --distance 0.54 --angle 0.16 --rise 0.22 --out target/ceramic.png
~~~

Day and Standard differ only in material rendering. The extension layers filtered world-space pigment strokes, caps gloss and shifts light and shade while retaining Bevy shadows. Only use this coordinate system for fixed scenery. A moving character needs strokes anchored to UVs. The capture runs for 90 frames and assumes local assets are ready by frame 65.

The first house had conflicting roof axes and detached wall details. Corrected before these captures. The remaining masonry joints, repeated shutters and timber need authored edge wear and painted maps. The jug uses dense vertex colours to test the pattern. Bake that design before runtime use. Mira still needs a sculpt, rig and expression test. Do not expand to the village from this pass.
