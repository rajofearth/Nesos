# Courtyard study 02

[Day](lane-day.png) · [Dusk](lane-dusk.png) · [Eye level](lane-close.png) · [Standard material](lane-standard.png)

This is a static lighting set. The original isolated house is preserved at a8c591a. The current GLB includes the lane, a distant sky surface, two stairs, the olive, garden pottery and adjoining facades. It has no collision or interiors. Run from `stories/sea-remembers` in PowerShell.

~~~powershell
$env:WGPU_BACKEND='vulkan'
cargo run --release --locked --target aarch64-pc-windows-msvc --bin artlab -- --inspect --distance 9.5 --angle 0.25 --height 3.1 --z 2.6 --rise -0.145
~~~

WASD flies, Q/E move vertically, arrow keys look, 1 selects day, 2 selects dusk and Escape exits. Replace --inspect with --out target/lane.png for a capture. Add --light dusk or --plain for comparisons.

Rebuild using python -B tools/artlab/house/build_house.py with numpy, trimesh and Pillow. The ImageGen atlas is a source material containing limestone, green boards, paving and oak. The mesh builder assigns UVs, embeds the texture and bakes plant and roof geometry. Camera images are unedited Bevy captures. The fragment shader uses a study-specific backdrop, glass tint selection and a local lamp term tied to this set. Move those into dedicated materials and lights before using them elsewhere. The static geometry is dense and repeats details across the facade. The peripheral buildings are unfinished. No character is included.
