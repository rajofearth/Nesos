# Playtest Visual & Physics Bug Tracker (`v0.6.0` / `v0.6.1`)

Critical audit from real interactive free-fly, walking, wading, night, and river playtesting. Every subagent fixing one of these issues MUST visually compare its new screenshot against the attached reference image below before marking an issue resolved.

---

## BUG-01 — High-altitude river breaks into white polygons, coarse terrain seams & abrupt forest cutoff
- **Evidence**: ![High altitude river, terrain & forest](v0.6-playtest/01-high-altitude-river-terrain-forest.jpg)
- **What's broken**:
  1. Viewing the valley from high altitude (`XYZ 834, 134, 291`), the river splits into disconnected white geometric diamonds poking through hills because the radial river mesh is too coarse/short at long distance.
  2. Terrain LOD triangles become visibly faceted with harsh straight crease lines across farmland closes.
  3. Trees stop abruptly at the `490 m` stand radius, leaving dark canopy-shadow blotches painted on bare ground with no trees above them.
- **Target files**: `assets/downs_water.wgsl`, `assets/downs_terrain.wgsl`, `src/downs/woods.rs`, `assets/downs_woods.wgsl`
- **Done when**: Flying at `y = 130 m` shows a continuous smooth river ribbon, non-faceted hills, and canopy shadows strictly matching visible trees.

---

## BUG-02 — Ghostly alpha-dithered distant trees & harsh grass-to-hill cutoff
- **Evidence**: ![Distant dithered trees and grass cutoff](v0.6-playtest/02-far-tree-dither-and-grass-cutoff.jpg)
- **What's broken**:
  1. Far trees (`365–435 m`) dither out into noisy gray dot clouds against the bright sky.
  2. Beyond the grass mid-ring, bare hills show a visible step in color/texture brightness.
- **Target files**: `assets/downs_woods.wgsl`, `assets/downs_terrain.wgsl`
- **Done when**: Distant trees dissolve cleanly into atmospheric aerial haze instead of noisy dot static, and terrain color matches the grass horizon seamlessly.

---

## BUG-03 — Flying close to / into hills clips underground and turns hills invisible
- **Evidence**:
  - ![Terrain underside plank](v0.6-playtest/03-hill-clip-invisible-underside.jpg)
  - ![Close hill slope seam](v0.6-playtest/04-hill-slope-close-seam.jpg)
- **What's broken**:
  1. Free-Fly (`F3`) allows flying directly inside/under hills (`cam.y < terrain_height`), where single-sided terrain becomes invisible and slices across the screen like a floating plank while grass underneath remains visible.
  2. Even near steep slopes, coarse terrain triangles can sit below the exact `terrain_height` sampled by grass blades, causing floating/clipped ground planes.
- **Target files**: `src/downs/player.rs`, `src/downs/mod.rs`, `assets/downs_terrain.wgsl`
- **Done when**: Free-Fly camera and player body are strictly clamped above `terrain_height + 0.55 m` (never clipping inside hills), and close terrain tessellation matches `terrain_height` cleanly on steep slopes.

---

## BUG-04 — Polka-dot / leopard-spot dark green pattern across bare hillsides
- **Evidence**: ![Polka dot dark spots on hillside](v0.6-playtest/05-bare-hill-polka-dot-dark-spots.jpg)
- **What's broken**: A repeating regular grid of dark round spots covers bare hillsides outside the grass radius (caused by periodic cellular/clump noise or tiling shade modulation in `downs_terrain.wgsl`).
- **Target files**: `assets/downs_terrain.wgsl`
- **Done when**: Bare distant hillsides show natural organic multi-scale meadow/soil variation with zero repeating dark dots or grid patterns.

---

## BUG-05 — Flat 2-triangle cardboard pond cattails ("pond corn plants")
- **Evidence**: ![Flat cardboard cattails at night](v0.6-playtest/06-flat-cardboard-cattails-night.jpg)
- **What's broken**: Riverbank/pond cattails (`mode 5` in `src/downs/grass.rs`) are flat 2-triangle brown ovals on flat-shaded straight strips — obvious paper cutouts up close or under the night torch.
- **Target files**: `src/downs/grass.rs`, `assets/downs_grass.wgsl`
- **Done when**: Cattails have 3D rounded cylindrical velvet brown spikes (multi-sided prism/tapered cylinder with smooth radial normals), thin stems, and slender arched reed blades.

---

## BUG-06 — Sun lens glare shines straight through the 3rd-person character's head/body
- **Evidence**: ![Sun glare shining through character head](v0.6-playtest/07-sun-glare-through-character-head.jpg)
- **What's broken**: `lens_flare.rs` only raycasts analytic terrain/mountains/woods and renders without occluding against the player's head/torso, so the solar starburst sits right on top of the traveler's head when backlit.
- **Target files**: `src/downs/lens_flare.rs`, `assets/downs_lens_flare.wgsl`
- **Done when**: When the 3rd-person character's head, shoulders, or torso sit between the camera and the sun, the sun glare smoothly dims/occludes behind them (plus subtle rim-edge peek when grazing the silhouette).

---

## BUG-07 — Zero collision on river boulders & giant flat gray apron halo around rocks
- **Evidence**: ![Standing inside boulder with flat gray apron](v0.6-playtest/08-boulder-no-collision-and-gray-apron.jpg)
- **What's broken**:
  1. `player.rs` collides with tree trunks (`woods`) but NOT `RiverStone` boulders (`river_life.rs`), so the player walks straight inside rocks.
  2. The boulder waterline collar renders as a huge opaque flat matte-gray oval ring around the rock instead of delicate broken water foam.
- **Target files**: `src/downs/player.rs`, `src/downs/river_life.rs`, `assets/downs_water.wgsl`
- **Done when**: Player collides smoothly with river boulders (able to step/jump onto or slide cleanly around them, never clipping inside), and rock-water contact shows crisp natural translucent foam & ripple rings with zero flat gray halo.

---

## BUG-08 — Broken waterline half-submerged cut-plane & rain falling underwater
- **Evidence**: ![Waterline cut plane and rain underwater](v0.6-playtest/09-waterline-cut-and-underwater-rain.jpg)
- **What's broken**:
  1. Straddling `y ≈ 0.0` shows a harsh flat opaque teal stripe across the screen with no realistic underwater fog/absorption on the character or smooth waterline transition.
  2. `assets/downs_rain.wgsl` renders rain streaks below `y = 0.0` (raining underwater!).
  3. Underwater lighting/optics need real Beer-Lambert volumetric feel, refracted caustics, and zero flat horizon slab artifact.
- **Target files**: `assets/downs_water.wgsl`, `assets/downs_rain.wgsl`, `src/downs/river_life.rs`
- **Done when**: Rain streaks clip cleanly at `y = 0.0` (zero underwater rain), camera/waterline transitions smoothly without a harsh opaque slab, and looking underwater reads with realistic teal depth absorption, Snell's window overhead, and crisp caustics.

---

## BUG-09 — Giant 4m milky-white wading foam blob & floating black shadow dot in water
- **Evidence**: ![Milky white wading foam cloud and black dot](v0.6-playtest/10-wading-white-foam-blob-and-black-dot.jpg)
- **What's broken**:
  1. Wading in the river spawns a gigantic blurry 4-meter opaque white milk/fog patch (`wade_data` foam overblown) that turns the traveler's legs solid white instead of looking like real water wakes.
  2. A solid black circular shadow dot floats beneath the player on the water surface (foot contact shadow disc / `beam.rs` shadow projecting onto the water instead of fading out in water!).
- **Target files**: `assets/downs_water.wgsl`, `src/downs/river_life.rs`, `src/downs/player.rs`, `assets/downs_lamp.wgsl`
- **Done when**: Walking/running through the river produces crisp, localized concentric ankle ripple rings, directional V-wake specular glints, and delicate fine translucent froth right around the shins/feet (zero giant white cloud!), and the dark contact-shadow dot fades cleanly underwater.
