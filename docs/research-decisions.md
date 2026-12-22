# Nēsos — research decisions

22 December 2026. Digest of the five documents in `docs/research-inputs/`, checked against the
code in this checkout, with the decisions that follow from it. No build, no runtime capture and no
git commit was made. Only `assets/water.wgsl` was edited in this pass; `src/forest.rs`,
`src/menu.rs` and the other shared files were read, not changed.

Inputs:

| Document | What it is | Evidence level |
|---|---|---|
| [fieldwork.md](research-inputs/fieldwork.md) | Fieldwork/Grove/AllWeatherJS audit, Studio grass and wake solver, water optics, Eri Dervishi terrain posts | Repository cloned at `42a467f2db25f330b61978c3c01d31c367139d5d`; Node suite 37/37 pass; X posts viewed in browser; no GPU run |
| [technical.md](research-inputs/technical.md) | Blender impostor talks, Crimson Desert talk, asset audit, character/torch/water/performance brief | Captions + sampled frames of one conference video; remote repository snapshot; Snapdragon not benchmarked |
| [vk/01-LIGHTWEIGHTVK-TECHNICAL-WALKTHROUGH.md](research-inputs/vk/01-LIGHTWEIGHTVK-TECHNICAL-WALKTHROUGH.md) | LightweightVK AI sample adapted to Nēsos | Pinned `80294625b5d69634bcee956ce780a55b5e12013f`, static read of 14,978 lines, no build |
| [vk/02-LIGHTWEIGHTVK-SOURCE-ATLAS.md](research-inputs/vk/02-LIGHTWEIGHTVK-SOURCE-ATLAS.md) | Line-by-line navigation index of the sample | 13,202/13,202 lines mapped, no correctness proof |
| [vk/03-LIGHTWEIGHTVK-ASSETS-REFERENCES.md](research-inputs/vk/03-LIGHTWEIGHTVK-ASSETS-REFERENCES.md) | Asset/dependency manifest and 58-item bibliography | 4 pinned downloads verified by SHA1; no assets checked into that repo |

Everything below marked "reported" is a creator's own number, not our measurement.

---

## 1. Fieldwork: spring wake, blade-field grass, measurable mismatch

**Grass is a field, not entities.** Studio draws one 10-vertex strip per four-segment blade and
derives root position, width, height, lean, flower state from the GPU instance index
([meadow.js L83–310](https://github.com/lewodro/fieldwork/blob/42a467f2db25f330b61978c3c01d31c367139d5d/meadow.js#L83-L310)).
Bend is weighted by squared normalised height, so roots never move; neighbouring roots share a
phase so gusts travel across the meadow. Documented cap is 136,000 stems, i.e. 1,088,000 strip
triangles before visibility — a draw-count claim, not an Adreno result. The preview lesson is the
useful part: fine blades, coherent large waves, dark roots, sunlit tips.

**The wake solver is the strongest single find.** It lives in
[index.html L671–721](https://github.com/lewodro/fieldwork/blob/42a467f2db25f330b61978c3c01d31c367139d5d/index.html#L671-L721),
not in the core module. A screen-space grid (height 100, width 32–260 by aspect) runs two damped
wave fields:

```
V' = K·Laplacian(D) − R·D − C·V + contact
D' = V
```

with grass coefficients 598/82/4.6 and water 260/23/3.7, velocity updated before displacement
(semi-implicit Euler), time sliced to ≤1/90 s, `tanh` saturation, and a residual that keeps moving
≈2.2 s after the brush stops. It needs no compute shader; the demo uploads a texture per draw.

**Decision:** port the equations, not the grid. A screen-space field moves with the camera and
cannot handle depth or two feet. The world-space variant already specified in LightweightVK
(below) is the right host. Our current system is a one-shot directional push from
`src/avatar.rs:96-98` into `assets/grass.wgsl:40-50`; it has no velocity, no persistence and no
Laplacian, so grass springs back only because the contact vector is overwritten by the next
footstep. A world-space 128² or 256² RGBA16F pair (256 KiB / 2 MiB) with 60–90 Hz fixed steps is
the upgrade, driven by the real foot/shin positions rather than the camera.

**Water in Fieldwork is optics, not displacement.** Depth is distance from the water plane to the
analytic terrain; four directional waves at wavelengths 2.2/1.3/0.78/0.44 with deep-water
dispersion `ω ∝ √(g·k)`; refraction ratio ≈0.75; exponential RGB extinction with red loss;
Schlick Fresnel between refracted body and a mirrored scene render; foam from shallowness and
waterfall impact; moving caustics on the bed. No vertex displacement, no body interaction
([meadow.js L310–522](https://github.com/lewodro/fieldwork/blob/42a467f2db25f330b61978c3c01d31c367139d5d/meadow.js#L310-L522)).
Our `assets/water.wgsl` already has the depth-grid absorption, planar mirror reflection and a
four-wave slope sum, so the remaining gap is exactly the two things this pass started on: bottom
detail and night response. The physical wake stays a separate job.

**Two concrete bugs worth blocking on later.** The browser renderer transforms the integer seed to
a float in [0,200) before terrain generation ([meadow.js:619](https://github.com/lewodro/fieldwork/blob/42a467f2db25f330b61978c3c01d31c367139d5d/meadow.js#L619))
while the core generator uses the raw integer. For seed 12345 at (x,z)=(1,4) the two terrains
differ by 0.359 m (−1.393793 m vs −1.035047 m) — a contract error, not float noise. Also the CPU
blade bake has no water/cliff validity gate: 156 of 1500 baked roots sat under the pond surface.
Our terrain is analytic (`src/world.rs:87-129`) and shared by every consumer, so neither bug
exists here; the transferable rule is "one seed/height contract, one validity mask".

**Grove is the authoring model, not the runtime art.** Sparse 4 m chunks of 16×16 cells at 0.25 m,
integer hash of X/Z/seed/salt, a 1 m feature grid and a 0.5 m ground-cover grid, terrain edits as
strokes with full-chunk undo, and biome suitability from elevation/slope/moisture
([grove/world.js](https://github.com/lewodro/fieldwork/blob/42a467f2db25f330b61978c3c01d31c367139d5d/grove/world.js),
[grove/ecosystem.js](https://github.com/lewodro/fieldwork/blob/42a467f2db25f330b61978c3c01d31c367139d5d/grove/ecosystem.js)).
Its minified style and disabled frustum culling are wrong for us. Worth copying: species/variant
pooling, a shared forest-clearance mask, and the root/terrain congruence test for floating trees.

**Terrain production (Eri Dervishi, reported).** Two stage videos:
[erosion breakdown](https://x.com/eridots/status/2135122666482803108) reports 169 intermediate
images, 58 stream-power sweeps, ≈4.8 M hydraulic droplets from 8 m to 1 m sampling, 28 thermal
iterations, a 0.5 m rock cut, ≈19 s on an M2 Pro. The
[four-stage pipeline](https://x.com/eridots/status/2134743892641890668) reports 0.5 m heightfield
sampling against a 16 km vista, ≈30 s generation, ≈11,000 cliff/rock objects, 58,000 trees,
>100,000 props; [roads are carved after erosion](https://x.com/eridots/status/2135069269708636432);
[two resident heightmaps plus a CDLOD quadtree, no chunk streaming](https://x.com/eridots/status/2134954454243803396);
[visible cliff detail is added meshes, not heightfield](https://x.com/eridots/status/2134764884013244830).

Raw U16 residency, which is the number that decides our approach:

| Layer | Grid | Raw |
|---|---:|---:|
| 16 km / 16 m | 1001² | 1.91 MiB |
| 1 km / 0.5 m | 2001² | 7.64 MiB |
| 2 km / 0.5 m | 4001² | 30.53 MiB |
| 16 km / 0.5 m | 32001² | 1.91 GiB |

**Decision:** no 16 km heightfield, no 3000-step GPU erosion at startup. Our playable area is
≈500×500 m and the terrain is already analytic, so an isolated offline erosion/cut experiment
(513² or 1025² tile, 0/5/20/50 stream-power passes, 0/10/30 thermal) is the only justified next
step. Implement from primary sources, not from the videos:
[Schott et al. 2023 + StreamPowerErosion](https://hal.science/hal-04049125v1),
[Cordonnier et al. 2016](https://perso.liris.cnrs.fr/apeytavi/website/publication/hal-01262376/),
[Lague Hydraulic-Erosion Erosion.cs](https://github.com/SebLague/Hydraulic-Erosion/blob/master/Assets/Scripts/Erosion.cs),
[Strugar CDLOD](https://github.com/fstrugar/CDLOD). TheRetroDev's
[book post](https://x.com/TheRetroDevs/status/2134693876988313997) is a reading list, not a
technique: *Real-Time Rendering, 4th ed.*, ISBN 9781138627000, with the free
[companion site](https://www.realtimerendering.com/).

**Weather.** AllWeatherJS 0.3.0 (`8e715ffa6f6e8761f96f9fff88a0ad16f54db00a`) carries sun/moon,
cloud cover, wind, precipitation, fog, independent soil/leaf/fabric wetness, snow and lightning,
with different drying rates per surface; Grove only consumes cloud cover, wind, rain and wetness
([grove-weather.js](https://github.com/lewodro/fieldwork/blob/42a467f2db25f330b61978c3c01d31c367139d5d/grove-weather.js)).
Adopt the state contract (one clock, one wind vector, separate wetness channels), not the renderer.

---

## 2. Technical pack: what our repository actually costs

**Target and baseline.** Lenovo IdeaPad Slim 5, Snapdragon X Plus X1P-42-100, Adreno X1-45,
16 GB shared, 1920×1200; 60 FPS is a target, not a result. The ~6 FPS debug capture is not a
release benchmark.

**Geometry is the immediate problem.**

| Asset | Triangles | Vertices | Use |
|---|---:|---:|---|
| `assets/rocks/fir_sapling/fir_sapling.gltf` | 433,021 | 515,299 | near hero, needs simplification/proxy |
| `assets/rocks/boulder_01/boulder_01.gltf` | 66,122 | 67,042 | placed 65×, ≈4.30 M tri if all drawn |
| `assets/rocks/fern_02/fern_02.gltf` | 6,232 | 4,337 | keep, close contact |

A 2048² RGBA8 texture with full mips is ≈21.3 MiB decoded, whatever the PNG weighs. These numbers
come from the remote snapshot in `technical.md §2`; they should be re-measured on the local
`firstone` assets before any bake, because the checkout has moved on since that audit.

**Impostor direction.** Two candidates: six orthogonal planes with a configurable proxy depth and
ray/plane reconstruction (Murphy's Blender Conference talk,
[BCON26](https://youtu.be/qBPuZ-1StZc)) versus hemi-octahedral bakes with three-view barycentric
blending (Brucks, [octahedral impostors](https://shaderbits.com/blog/octahedral-impostors/)).
Bake contract: albedo+coverage, local normal+AO, roughness/depth/translucency, per-view camera
basis and bounds, no baked directional light. LOD ladder 0–20 m full mesh, 20–80 m simplified,
80–250 m proxy, 250 m+ impostor, with hysteresis, shared pivot, and no double shadows during a
fade. `technical.md` is explicit that a two-triangle quad is two GPU triangles and that texture
atlas pressure, not triangle count, decides the win.

**Character / light.** Camera-as-player is still true in this checkout: `src/main.rs:429` walks the
camera transform, pushes out of trunks and blocks deep water; there is no capsule or skeleton.
Handheld flashlight specs from the doc: `SpotLight` at the lens, inner 12°, outer 25°, 20–30 m,
shadow-casting, cookie optional; torch is a `PointLight`, ~1200 lm, 9 m, warm ≈(1, 0.60, 0.27).
Our flashlight already exists (`src/avatar.rs:311-377`, `src/main.rs:301`) and toggles
`lamp.0.shadows_enabled`; the water shader samples that shadow at `assets/water.wgsl:114`.

**Water and grass requirements.** Layered solver: analytic distant flow + small near patch with
height/velocity state, fixed timestep, CFL `c·dt/dx ≤ 1/√2` for the explicit 2D wave step, wet/dry
mask, foot/shin volume + momentum injection, foam and spray in world space. The current depth block
at roughly −0.65 m is acknowledged as a placeholder. Grass: shared root position and normalised
height per vertex, `bend_tip = wind + contact`, recovery 0.5–2 s, conservative culling bounds,
shadow/depth passes deformed identically.

**Frame budget (targets, not measurements).** terrain/rocks 2 ms, vegetation 4, lighting/shadows
3, water 1.5, sky/fog 1.5, characters 1.5, post 1, reserve 2.17 — 16.67 ms total.

---

## 3. LightweightVK AI: the direct implementations worth porting

Pinned audit: 14 tracked files, 14,978 lines, one 13,202-line C++ translation unit embedding 80
named GLSL blocks, MIT. No assets, no build, no ARM64 run. Mesh/task shaders, buffer device
addresses and bindless descriptors are used and are **not** assumed available on Adreno.

**Grass motion compute, the exact port target.** `codeGrassFieldCompute`
([L4674–4736](https://github.com/corporateshark/lightweightvk_ai/blob/80294625b5d69634bcee956ce780a55b5e12013f/samples/001_GrassField.cpp#L4674-L4736)):
two 256² RGBA32UI images, 0.25 m cells over 64×64 m, previous state read with an integer origin
shift, new cells initialised to wind, damped spring toward wind at 1.2 Hz with 0.3 critical
damping, stiffness suppressed while trodden, collision strength decaying over 5 s, substeps
`ceil(dt·240)`, walker proxy radius pushes outward. The vertex stage reconstructs state by sampling
neighbouring cells ([L4151](https://github.com/corporateshark/lightweightvk_ai/blob/80294625b5d69634bcee956ce780a55b5e12013f/samples/001_GrassField.cpp#L4151)).
Total ≈2 MiB. This is the closest thing to a production answer for our grass complaint, and it is
a pure compute/vertex-shader pattern that WGSL can express.

**Octahedral impostors, exact ranges.** Direction mapping `hemiOctEncode/Decode` at
[L6146–6182](https://github.com/corporateshark/lightweightvk_ai/blob/80294625b5d69634bcee956ce780a55b5e12013f/samples/001_GrassField.cpp#L6146-L6182);
12×12 views at 128 px into 1536² atlases, three RGBA8 maps (albedo+coverage, normal+AO,
depth+translucency+specular), baked with MSAA scratch
([L11332–11425](https://github.com/corporateshark/lightweightvk_ai/blob/80294625b5d69634bcee956ce780a55b5e12013f/samples/001_GrassField.cpp#L11332-L11425));
view-facing quad and three-view reprojection at
[L6225–6362](https://github.com/corporateshark/lightweightvk_ai/blob/80294625b5d69634bcee956ce780a55b5e12013f/samples/001_GrassField.cpp#L6225-L6362);
premultiplied blending, reconstructed depth, relit normals, crown shadow from the nearest sun view
at [L6363–6509](https://github.com/corporateshark/lightweightvk_ai/blob/80294625b5d69634bcee956ce780a55b5e12013f/samples/001_GrassField.cpp#L6363-L6509).
Its 540 MiB of atlases is a desktop figure; start with 2–5 species at 8×8 or 12×12 and a smaller
atlas.

**Everything else that is real in the sample.** CDLOD terrain with continuous vertex/height morph
([L1465–1520](https://github.com/corporateshark/lightweightvk_ai/blob/80294625b5d69634bcee956ce780a55b5e12013f/samples/001_GrassField.cpp#L1465-L1520));
wetness from multiple-flow-direction accumulation + topographic wetness index
([L7224–7297](https://github.com/corporateshark/lightweightvk_ai/blob/80294625b5d69634bcee956ce780a55b5e12013f/samples/001_GrassField.cpp#L7224-L7297));
weather forecast with independent wetness/puddle/drying curves
([L10533–10768](https://github.com/corporateshark/lightweightvk_ai/blob/80294625b5d69634bcee956ce780a55b5e12013f/samples/001_GrassField.cpp#L10533-L10768)) —
reported full wetness after ≈4 s of heavy rain, puddles ≈8 s, drying over 60/480/800 s; rain volume
40×24×40 m with a 300,000-drop source cap; puddle reflection uses previous-frame scene colour,
not a fluid; Hillaire LUTs 256×64 transmittance, 32² multiscatter, 192×108 sky-view, 128×72×48
aerial froxels; cloud volumes 128³ + 32³; per-pass timestamp profiler; deterministic Bézier fly-by
with AVI capture.

**What it does not have:** any character rig, IK, foot contact, handheld light, or water
displacement/buoyancy. Its "walker" is a circle around the camera. Do not cite its puddles as water
physics.

**Memory reality check.** Its nominal uncompressed totals: ≈540 MiB impostor atlases, ≈320 MiB
terrain maps, ≈192 MiB shadows, ≈70 MiB 4×MSAA HDR, 2 MiB grass, 8 MiB cloud volumes. 16 GB
unified is not 16 GB of dedicated VRAM; none of those defaults belong in our first pass.

The source atlas (`vk/02`) is the navigation layer: every range and symbol above maps to an exact
line range, and its own summary states 13,202/13,202 lines covered with no gaps. Use it to pull raw
GLSL at the pinned commit rather than trusting summaries.

`vk/03` is the provenance check: that repository contains **no** checked-in meshes, textures or
rigs. The only file assets are the pinned font, the CC0 C208B aircraft GLB (270,128 bytes, 3,292
triangles, 9,876 vertices, no skin/animation), and the four manifest dependencies. 41 dependency
entries and 27 optional content entries are pinned; 58 bibliography bullets cover trees, grass,
terrain, atmosphere, clouds, weather, shading and vegetation optics. Safety note that matters if
anyone runs it: `third-party/bootstrap.py:37` disables TLS certificate verification and the manifest
supports `eval` predicates and script execution. Static reading and direct pinned downloads only.

---

## 4. Map of research to this checkout

| Research topic | Where it lands here | Current state |
|---|---|---|
| Custom water, depth absorption, mirror reflection | `assets/water.wgsl`, `src/main.rs:32-55`, `src/main.rs:220-234` | depth grid + planar reflection + 4-wave slope + torch shadow already present; bottom detail and night response added this pass |
| Riverbed depth source | `src/avatar.rs:84-95` builds 32×32 cells at 1.5 m (48 m) around the player, `y = −world::height` | grid recentres on whole cells; this is the data the shader's `bed` binding samples |
| Terrain/river shape | `src/world.rs:21-25` `river()`, `:87-129` `height()` with channel cut, banks, basin, firstone relief | analytic, deterministic, shared by placement and water |
| Sun/night state | `src/menu.rs:1262-1278`: light direction from `|sin|` elevation, `lighting = dir.extend(day)`, fog density `0.015 + 0.037·(1−day)` | water reads `lighting.w` as day factor; night was a straight multiplication toward black |
| Grass wind + contact | `assets/grass.wgsl:18-76`, `src/avatar.rs:96-98`, `src/meadow.rs:14-38` | one directional push with distance fade, no velocity or persistence |
| Directional shadow fade | `src/forest.rs:726-761` patches Bevy's `fetch_directional_shadow` | shared file, left untouched |
| Water plane and follow | `src/stream.rs:46`, `:348-356`, `:435-447`; plane at `src/main.rs:224` is 260×260 m, `RenderLayers` 1 | shader's 48 m bed grid clamps to its last cell beyond ≈24 m from the player; distant depth is therefore approximate |
| Flashlight shadow on water | `src/avatar.rs:311-377` sets `beam`/`ray`, `src/main.rs:301`; `assets/water.wgsl:111-116` | `fetch_spot_shadow` path preserved exactly; `spot` still gates transmission |
| Terrain LOD / impostors | nothing yet in `src/forest.rs` beyond chunk buckets | the fir sapling and 65 boulders are the A/B targets |
| Weather state | no shared resource; `src/menu.rs:1246-1268` derives wind from pressure for foliage only | one-clock weather state does not exist yet |

## 5. What changed in `assets/water.wgsl`

Two additions, both inside the existing fragment path. The shadow fetch, beam cone, reflection UV
and alpha-mode contract are unchanged.

**Stream bottom: gravel and cobbles.** A `cobble()` helper evaluates a 3×3 jittered-cell Worley,
returning a rounded dome height, a per-stone tint and a seam mask (≈0.47 m stones from
`p·2.05`, ≈0.18 m grit from a second octave). In the fragment:

- `detail_fade = (1 − smoothstep(0.05, 0.4, fwidth(p))) · (1 − smoothstep(0.3, 2.8, depth))`
  keeps detail in shallow water near the camera and fades it with pixel footprint, so there is no
  sub-pixel shimmer at distance.
- `path_length` uses `depth − relief`, where `relief = stone.x·0.15 + grit.x·0.055`: pebble crests
  sit proud of the silt and read as shallower water.
- `transmission` is multiplied by `mix(1, 0.78 + 0.5·stone.x, detail_fade·0.6)`, so crests show
  more bed through the water and seams read darker and siltier.
- Two drifting wave crests (`swell` at 4.3/6.1 and 5.7/3.9, rotated and counter-drifting) intersect
  into a caustic band pattern, applied only on stone seams and only in shallow water; it is tinted
  by a sediment albedo and scaled by daylight so the effect is not a neon decal.
- A small sediment tint is added to the body colour, scaled by `detail_fade`, so gravel colour
  survives even where the mirror reflection dominates.

**Night surface highlights.** Night is derived as `night = 1 − lighting.w`, using the existing
`day` channel that `src/menu.rs:1277` writes. Added on top of the unchanged day terms:

- a cool moon tint `(0.62, 0.74, 0.96)` with a broad sheen `pow(alignment, 24)·0.10` and a sharp
  glint `pow(alignment, 300)·0.70`, both weighted by `night` and by Fresnel, so highlights break up
  along the existing ripple normal instead of forming a flat white spot;
- a small Fresnel sky term `night·(0.01 + 0.075·fresnel)` so the surface stays readable when the
  mirror pass returns a nearly black night scene;
- the water body term changed from `body·lighting.w` to `body·(0.2 + 0.8·lighting.w)`, which is
  identical at day and leaves a faint green presence at night instead of pure black.

The torch term at the return statement is untouched, so the flashlight still lights the ripples and
still respects `fetch_spot_shadow`. No new bindings, no Rust changes, no changes to the reflection
camera or `NotShadowCaster` flag.

**Not verified:** shader compilation and visual result. No build was run by instruction; the WGSL
should be validated with `./play.ps1` on the Snapdragon, checking day, dusk, night, and a torch
sweep across the river, and confirming the cobble pattern does not alias at 20–40 m.

## 6. Prioritized decisions

**P0 — measure, then protect the baseline.** Capture the current fixed-seed walkthrough on the
Snapdragon at native 1920×1200 with the existing `play.ps1`/`verify.ps1`, record CPU/GPU frame-time
histograms (P50/P95/P99), process memory and draw calls. The 6 FPS debug figure cannot guide
anything. Re-count the local `firstone` meshes; the 433k/66k triangle figures are from an older
snapshot.

**P0 — one asset A/B before any engine work.** Decimate `fir_sapling` and `boulder_01`, bake
normals, and build one 8×8 and one 12×12 hemi-octahedral atlas for the sapling. Compare full mesh,
simplified mesh, six-plane proxy and octahedral proxy at identical seed/camera/time, day and night,
with the flashlight on. Pick by measured frame time and motion, not triangle count. Do not raise
the boulder to 65 detailed instances during the test.

**P1 — grass interaction field, not a shader tweak.** Port the LightweightVK compute pattern:
128² or 256² state, integer recentre, wind-initialised new cells, damped spring, strength decay,
`ceil(dt·240)` substeps. Feed it from the player capsule and swept feet once the rig exists; until
then, feed the same `avatar.rs` trail that already drives the wake, but in world space. Acceptance:
roots fixed, camera rotation does not move the wake, standing contact persists without footstep
spam, walking leaves a visible recovery trail, stable at 30/60/120 render rates and through a
teleport.

**P1 — character before deeper water physics.** Split `PlayerRoot` (capsule/velocity) from
`CameraPivot`, add foot contact queries and the right-hand sockets. The flashlight and torch
already exist, so the follow-on is correct grip/origin and shadow range, not new lighting systems.
Without real feet, both the grass field and the water solver are fed by a camera proxy again.

**P2 — local water solver and wading.** Keep the far analytic/mirror surface; add a near patch with
water depth and horizontal velocity from `world::height`, inject foot/shin volume and momentum,
displace vertices, and blend at the patch edge. Replace the −0.65 m hard block with depth classes
(dry/ankle/knee/waist). Use the Kellomäki and Campo Santo references already cited. This is a
different feature from the optics work done here and should not be smuggled into `water.wgsl`
before the CPU state exists.

**P2 — shared weather state.** One resource: time of day, sun/moon direction, cloud cover, wind
vector and gust, rain intensity, fog extinction, wetness channels. Consumers: sky, fog, foliage
wind (replacing the pressure-derived vector in `menu.rs`), water roughness, puddle masks, audio.
Adopt the dependency graph from LightweightVK/AllWeatherJS, not the time constants.

**P3 — offline terrain experiment.** A 513² or 1025² tile of the river bend with 0/5/20/50
stream-power passes, droplet budgets normalised to area, 0/10/30 thermal passes, then a road/river
cut after erosion, then cliff meshes. Compare same-camera stages, drainage consistency, generation
time and file size. Only adopt into production if walkability, collision and the current art
direction survive.

**P3 — CDLOD / residency.** Only if terrain draw cost shows up in the P0 profile. A coarse resident
vista plus a fine resident playable area is enough for 500 m; streaming would add complexity for no
proven gain.

**Explicitly declined for now:** importing Fieldwork presets, Three.js or WebGL renderers;
Mesh/task shaders, bindless and buffer-device-address paths from LightweightVK; 4× MSAA sample-mask
LOD fades (MSAA is off in `main.rs`); the 12×12 atlas at 1536² for 15 species (540 MiB nominal); the
3000-step GPU erosion; volumetric cloud raymarch; full Navier–Stokes water.

## 7. Open questions / risks

- **Night reference.** `lighting.w` is a hand-authored day factor, not a physical moon intensity.
  The new night terms are art-directed around it; if the dusk curve in `menu.rs` changes, the moon
  sheen weights need a re-look.
- **Bed grid extent.** Beyond ≈24 m from the player the 48 m depth grid clamps, so the new gravel
  detail is only meaningful near the player (which is also correct for cost). Distant shallows will
  still use the clamped depth. If that reads wrong at the far river bend, the fix is a coarser
  wide-area depth source, not more pebble noise.
- **Reflection at night.** The mirror pass renders the real scene, so night water depends on that
  pass being exposed correctly. `menu.rs` sets fog density up at night and dims the sun; if the
  mirror target goes fully black the new sky/Fresnel term is the only thing keeping the river
  readable, which is a mitigation, not a correct reflection.
- **Alpha semantics.** The returned alpha is `1 − transmission`. Any future change that adds
  additive colour must keep alpha in [0,1] (now clamped) or the blend will invert.
- **Unmeasured.** Every performance and visual claim about the new shader is untested on the
  Adreno X1-45. No build was run.
