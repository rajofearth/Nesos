# Homecoming | ferry benchmark

## Walk test only

The standalone Homecoming blockout at 2432b12 is rejected as art. It preserves a 20 m deck, a 2 m gangway with a 20 cm drop, the quay, an orange stall and three frontage positions. Use it only to test scale and movement. Nothing here establishes a final character, building or ship design.

From the `stories/sea-remembers` folder on Windows ARM64, run `cargo run --release --locked --target aarch64-pc-windows-msvc --bin homecoming`. Click to look, use WASD to walk and Space to stand. The arrow keys turn. Keys 1–3 recall the seated, quay and reverse views. Escape releases the mouse, then exits.

Append `-- --bench` to capture three views and walk the player from the opening position to the quay and back with the same movement solver. The release run reached (7.77, 1.47, 0) and returned to (1.77, 1.67, −1.71) standing. The two unit tests cover the gate, slope, rail, deck ends, stall, steps, bollards and Mira exclusion. This tests movement numerically. Physical keyboard and mouse input still needs a player check.

On Adreno X1-45, native ARM64 Vulkan at 1280 × 720, 4× MSAA, 300 frames per stationary view, this run averaged 159.2, 58.8 and 58.7 fps respectively. The 95th percentile frame times were 10.07, 17.87 and 19.05 ms. Presentation varied across runs. These short measurements describe the cheap blockout only.

## Visual rejection

Compare the [concept](early-study.png) with [Downs daylight](../../../island/docs/daylight-bend.png) and [the meadow](../../../island/docs/river-meadow.png). The blockout loses the real canopy silhouette, water depth, fine surface response and contact shadows. The character is a rigid assembly with no usable facial topology or hand rig. Further detailing those shapes would leave the underlying problem in place.

Keep the camera scale and clearance tests. For a real Mira close-up, commission or author a continuous skinned mesh with eyelids, mouth interior, expressive brows, articulated fingers, grouped hair locks and a shirt shaped around the leaning pose. Review a turn, point and rail contact from the seated camera before expanding the cast. The ship needs a curved hull, welded details, deck furniture with worn edges and working side gate. Houses need local stonework, fitted joinery and tile edges seen through the same coastal light.

## Downs camera study

The new shot is a separate smoke-test view in the existing Downs renderer. The bench, rail, fittings and line are set relative to a deck datum 1.45 m above the water. The seated eye sits another 1.28 m above the deck. The camera uses the existing free-flight support mode so the ground solver cannot pull it below the deck. No such override applies during a normal game.

Run from the workspace root on Windows ARM64.

```powershell
$env:WGPU_BACKEND = 'vulkan'
cargo run --release --locked --target aarch64-pc-windows-msvc --bin downs -- --smoke --deck-study --clean --res 1280x720 --quality high --out target/deck.png
```

The shot uses the existing coast, sky, surf, time of day, grading and woodland meshes. Ten trees have explicit placements in this view. The surrounding landscape still comes from the legacy Downs world. This is a rendering study, not a proposed way to generate the campaign map.

[Weathered Brown Planks](https://polyhaven.com/a/weathered_brown_planks), [Blue Metal Plate](https://polyhaven.com/a/blue_metal_plate) and [Rusty Metal 02](https://polyhaven.com/a/rusty_metal_02) are [Poly Haven CC0](https://polyhaven.com/license) diffuse maps. The study uses the 1K JPG downloads converted to PNG without resizing. The last map supplies provisional fibre colour on the swept line. It needs replacement with actual rope material. No purchased content. The study lives under assets/deck-study, so the current tracked-asset packager will include these maps in future archives.

The frame is a material and camera check only. The deck does not move, and it has no walkable collision in Downs. There is no approved Mira, hand, family photo, hero ferry hull or village in this view. The separate blockout remains the only playable crossing.

## Art review

Keep the textured ferry deck as a legacy Downs study. The story needs a separate visual development pass before scene production. Compare an authored character head in motion, a painted limestone and wood material sample, and a prop under sun and shade against early-study.png. Review actual engine captures before expanding the cast or village. The existing deck and movement blockout do not set the campaign style.
