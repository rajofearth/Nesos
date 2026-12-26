# Nēsos visual rework plan

25 December 2026. Research and implementation plan for the river-meadow branch (`study/river-meadow`, Bevy 0.17.3 / Vulkan). This pass changed no source code at the time of writing; it is the working brief for the follow-up changes.

Evidence used:

- Latest local run captures, 22 December: `C:\Users\Yashraj\AppData\Local\Nesos\logs\run-1797947231507\view-2-1.png` (day river), `view-12-2.png` (settings over night water), `C:\Users\Yashraj\AppData\Local\Nesos\logs\run-1797943252823\view-1722-40.png` (pause over meadow).
- Runtime log `C:\Users\Yashraj\AppData\Local\Nesos\logs\run-1797947231507\session.log`.
- Repo root `capture.png` and `grove.png` are from 20 December and are stale.
- Source and shaders: `src/forest.rs`, `src/stream.rs`, `src/meadow.rs`, `src/cover.rs`, `src/avatar.rs`, `src/horizon.rs`, `src/main.rs`, `src/menu.rs`, `src/world.rs`, `assets/water.wgsl`, `assets/sky.wgsl`, `assets/grass.wgsl`, `assets/soil.wgsl`.
- `docs/research-decisions.md` (earlier audit and prior decisions).
- Design references in `P:\Unity-Projects\nesos\DesignRefs` (look-only).
- Blueprint Bin MCP catalog (152 techniques, packs `open-world`, `big-scenes-fast`, `rivers-coasts`, `realtime-lighting`).

## 1. What Blueprint Bin provided

Blueprint Bin is a catalog of engineering guides tied to pinned lines in real repositories. For this game:

- 24 techniques are tagged `Rust`. Most are unrelated (audio, save/load, flight, client prediction). The two relevant Bevy/WESL guides are Hillaire sky scattering and meshlet LOD/culling; `ReanSchwarzer1/SomniumEngine` provides a Rust terrain material clipmap.
- Water guides with usable shader mechanisms: `SamG-Coder/smartcore-monsoon` (shallow river flow, WGSL), `ivanfioravanti/open-water-webgpu` (refracted-grid caustics, WGSL), `wave-harmonic/crest` (depth-aware refraction, HLSL).
- Atmosphere: `bevyengine/bevy` Hillaire sky LUTs (WESL), `TokisanGames/Sky3D` height fog (Godot), `SamG-Coder/solstice` cloud coverage and moving cloud shadows (WGSL).
- Vegetation and assets: `brunosimon/folio-2025` wrapped grass, `HungryProton/scatter` Poisson placement, `maxliebscher/GeoloJS` contact-settled rocks, `SamG-Coder/ProcThreeTree` tree growth and impostor capture, `corporateshark/lightweightvk_ai` hemi-octahedral impostors, `maxliebscher/threejs-procedural-rocks-cliffs` guarded QEM decimation.
- Animation: `guillaumeblanc/ozz-animation` soft-reach arm IK and offset aim.
- No guide covers a third-person handheld torch rig, character sockets, or shallow-river hydrology beyond shading. Stack labels are mixed (Unity, Three.js, Godot, C++/Vulkan, WebGPU); only the two Bevy/WESL guides and the WGSL shader guides are close to drop-in. Use the mechanisms and data contracts, not upstream code.

## 2. Current weaknesses

### 2.1 Environment too empty

The day capture from 22 December shows bare green slopes, a few fern props, and tall straight trunks with sparse foliage. Trees come from three embedded low-poly meshes (`src/firstone/A.bin` = 706 triangles, `B.bin` = 1010, `D.bin` = 2341; all under 86 KB), drawn as 19–28 m trees at 0.21–0.95 scale. `plant_trees` (`src/forest.rs:322-347`) tries only 480 candidates in ±27 m with 2.24 m minimum spacing. Streamed outer tiles add at most 44 trees per 28.8 m tile (`src/stream.rs:254-278`). Ferns and rocks spawn only in the near-player 8 m cover cells (`src/cover.rs`); outer hills have ground texture, sparse grass clumps and tussocks only.

### 2.2 Horizon and sky

`src/horizon.rs:27` is one 500 m UV sphere. `assets/sky.wgsl` is 26 lines: four-octave noise clouds plane-projected from `d.xz/(up+0.13)` and offset by `view.world_position.xz*0.016` (they slide with the camera), a fixed `mix(haze, blue, sqrt(up))` gradient, a hard-coded dusk tint, and a sun disc. Fog is plain exponential, 0.015 by day and 0.052 at night (`src/menu.rs`, `atmosphere`). Terrain streams a 7×7 ring of 28.8 m tiles, about 100 m around the player; beyond that there is the 260×260 flat water plane and the 500 m sky sphere. That gives the straight sea-like horizon behind the hills in the day capture. The reference valleys have layered ridges and forest walls.

### 2.3 Water changing reflections, streambed does not read as a stream

- `assets/water.wgsl` shades a single flat 260×260 m plane. Three `swell` noise octaves drift with `vec2(0.13, mix(-0.31, 0.48, inland))*t` (`water.wgsl:75-80`), unrelated to channel direction, so ripples and reflections slide across the stream instead of flowing downstream.
- Reflection is rendered into a quarter-resolution target (`src/main.rs:198-203`). `sync_mirror` turns the mirror camera off when `sun.illuminance < 400`. Distortion is a constant screen-space UV offset scaled by slope and clamped to the viewport (`water.wgsl:109-111`).
- Cobble and caustic detail only runs in shallow water near the camera (`detail_fade`, `water.wgsl:131-159`). The caustic is `pow(1 - |swell1 - swell2|*1.8, 5)`, which draws the white bean-shaped net visible across the shallow water in the day capture.
- Bed depth is a 32×32 grid at 1.5 m cells that clamps past about 24 m from the player (`src/avatar.rs:87-93`). Wake is four fading footstep marks (`src/avatar.rs:71-94`). There is no flow velocity, foam, or bed-anchored gravel.

### 2.4 Grass

The dense meadow is 100 prebuilt tiles covering ±28.8 m around spawn (`src/meadow.rs:66-77`, up to 1800 attempts per tile, visible 12–66 m). The pause capture from 22 December shows the near meadow already reads well, flowers included. Outside it, streamed tiles use sparse four-blade clumps (`src/stream.rs:287-333`). Grass contact is stateless: `src/avatar.rs:96-98` writes the current player position and smoothed travel vector into a uniform every frame, and `assets/grass.wgsl:40-50` derives the push from that position, so grass snaps upright when walking stops. Blades are `NotShadowCaster`.

### 2.5 Trees

Trees are 3 low-poly variants with tall, slender trunks and sparse foliage. Beyond the near ring, `forest::outer` uses two intersecting flat quads per tree (`src/forest.rs:503-541`) with no normals, no depth interaction, and no fade from detail mesh to proxy. That is the flat crossed-card look at distance.

### 2.6 Ground and assets

Streamed ground tiles are 48×48 vertices per 28.8 m (0.6 m steps); home tiles are 72×72 per 14.4 m. UVs repeat every 3 m. `assets/soil.wgsl` blends five textures with a procedural tint pass but no detail normals, height blending, cliffs or rock geometry. Hills are smooth and low. The 433k-triangle fir sapling and 66k-triangle boulder from `docs/research-decisions.md` come from an older snapshot; the current firstone path does not use them for trees, so re-measure before any bake.

### 2.7 Third-person flashlight

`avatar::grip` (`src/avatar.rs:235-347`) runs in `PostUpdate` after animation, only when the lamp is on, `body.third` is set and the camera arm is above 1.45 m. It overwrites upper arm, forearm and wrist rotations every frame from camera pitch (`-0.95 - pitch*0.35`, `-0.65 - pitch*0.25`, lines 284-293), fixes finger curls, builds the wrist rotation with `looking_at(cam.translation + cam.forward()*12, cam.up())` (lines 302-310), and teleports the torch prop and lamp to the computed hand point (lines 333-342). `avatar::flashlight` separately builds a camera-relative pose for all gear in `Update` (`src/main.rs:165-169`), and `body.facing` follows camera yaw. Result: the arm locks to the screen-centre aim point, twists with camera pitch, and snaps back to the animation pose when the light turns off or the arm pulls in, with no blend. The reference photo shows a relaxed grip near the body with the beam following the torch barrel.

### 2.8 Performance baseline

Local run on 22 December, 1280×800 Balanced: 47 FPS (21.3 ms) at t=2 s, 43–44 FPS around 14–16 s, 60 FPS later; 0.69–0.84 M triangles, 267 visible meshes of 1383 loaded, GPU 58.5%, CPU 35.4%, RAM 2.5 GB. README release figures: 31 FPS at 1920×1129 and 49 FPS at 1280×800. The 60 FPS goal is still open.

## 3. Recommended Blueprint Bin techniques

Ordered by priority. These are the same 12 ids shown with `show_techniques` during the research pass.

| # | Id | Variant / stack | Why |
|---|---|---|---|
| 1 | `water-surface-effects--samg-coder-smartcore-monsoon` | Shallow river flow, WebGPU/WGSL | Two-phase advected ripples, footprint-aware slopes, foam from 4–30 mm depth; replaces uniform drift in `water.wgsl` |
| 2 | `water-surface-effects--ivanfioravanti-open-water-webgpu` | Refracted-grid caustics, WebGPU/WGSL | Caustics from wave-slope refraction instead of the `swell1 - swell2` decal; can also feed bed and light shafts |
| 3 | `atmospheric-height-fog--tokisangames-sky3d` | Celestially lit exponential fog, Godot | Depth-reconstructed height fog with sun/moon scattering; gives valley haze and night colour |
| 4 | `atmospheric-scattering--bevyengine-bevy` | Hillaire LUTs, Bevy/WESL | Sky radiance LUT and aerial haze by ray and distance; replaces the 26-line gradient |
| 5 | `volumetric-clouds--samg-coder-solstice` | Cloud coverage control, WGSL | Percentile mapping so cloud cover matches sky area rather than thresholding noise clusters |
| 6 | `volumetric-clouds--samg-coder-solstice--moving-cloud-shadows` | Moving cloud shadows, WGSL | Projects sun transmission through the same cloud density onto ground and water |
| 7 | `procedural-scatter--hungryproton-scatter` | Poisson sampling with GPU relaxation, GDScript/GLSL | Seeded minimum-distance placement for ferns, shrubs and rocks with a shared clearance mask |
| 8 | `procedural-tree-growth--samg-coder-procthreetree` | Procedural tree growth, Three.js | Branch scaffolds, taper and leaf-on-shoot growth for varied crowns; fixes bare pole-tree look |
| 9 | `grass-rendering--brunosimon-folio-2025` | Toroidally wrapped grass instances, JavaScript | Fixed blade population wrapped around the camera, shaped from terrain data, camera-facing |
| 10 | `tree-impostor-capture--corporateshark-lightweightvk-ai` | Hemi-octahedral three-view impostors, C++/Vulkan/GLSL | Normal, AO, depth and translucency atlases with three-view blending and crossfade; replaces crossed quads |
| 11 | `inverse-kinematics--guillaumeblanc-ozz-animation` | Soft reach and offset aim, C++ | Two-bone soft-reach IK and offset aim for the torch arm, attached to the character instead of the camera |
| 12 | `mesh-lod-virtual-geometry--maxliebscher-threejs-procedural-rocks-cliffs` | Guarded QEM with Taubin smoothing, JavaScript | Offline decimation for heavy meshes before impostor bake; re-measure local assets first |

Secondary references kept in the plan but not in the 12-card set: `terrain-lod--reanschwarzer1-somniumengine` (Rust terrain material clipmaps), `terrain-lod--corporateshark-lightweightvk-ai` (CDLOD quadtree), `terrain-generation-erosion--seblague-hydraulic-erosion` (offline erosion), `character-controller--dimforge-rapier` (shape-cast character root), `weather-effects--maxliebscher-allweatherjs` (shared weather state contract), `culling--bevyengine-bevy` (two-phase GPU Hi-Z culling), `adaptive-render-quality--starknightt-firefly-jar` (separate pixel cost from simulation cost).

## 4. Phased plan

| Phase | Change | Guide source | Verification | Cost and risk |
|---|---|---|---|---|
| 0 | Fixed-seed day, dusk, night and third-person torch captures; record P50/P95 frame time, draw calls and visible triangles; re-measure local rock and fern meshes | none | Same shots before and after each step; baseline numbers recorded in the run journal | No runtime cost |
| 1a | Replace uniform water drift with two-phase flow-advected ripples along downstream direction, footprint-aware slopes and depth-gated foam | #1 shallow river flow (WGSL) | Day and dusk river views: ripples travel downstream, no shimmer at 20 m; frame time unchanged | One clock lookup and 1–2 texture samples, roughly neutral, low risk |
| 1b | Replace the `swell1 - swell2` caustic with a refracted-grid caustic map on bed and water; keep depth grid, add coarse wide depth source past 24 m; narrow cobble overlay to shallow gravel and tint by sediment | #2 refracted-grid caustics (WGSL) | Pebbles read through moving water, banks stay opaque, night water readable; capture 30 m from bend | 0.5–1.5 ms at 1280×800 or half-res map; risk of over-bright bloom |
| 1c | Layered height fog lit by sun/moon, then Bevy Hillaire sky LUTs and aerial perspective; fix cloud projection to direction-stable coordinates; soften clouds with percentile coverage | #3 height fog, #4 Bevy scattering, #5 cloud coverage | Ridge lines fade with distance, no sea horizon line, night sky no longer near-black, colour grade matches | LUT memory 2–4 MB, 0.3–0.8 ms; medium integration risk in `src/menu.rs` lighting |
| 1d | Add a distant ridge and forest-wall ring beyond the 100 m streamed tiles, driven by the analytic height function, and taller valley-side hills | none in catalog, custom geometry | Same river and `--wild` views show layered ridge lines instead of flat horizon | One or two low-poly meshes, negligible FPS cost |
| 1e | Separate player root from camera pivot; leave animation driving the arm, add two-bone IK with shoulder pole and soft reach placing wrist in character space; parent torch to wrist socket; blend weight over about 0.15 s; beam follows torch axis; aim target follows camera yaw/pitch with limits | #11 ozz soft reach and offset aim | Idle, walk, sprint, strafe, camera pitch sweep, torch toggle; wrist stays on hiker, beam near crosshair without locking arm | CPU noise; risk is bone names and basis in `src/avatar.rs:262-310`; no FPS change |
| 2a | Move fern and rock placement from near-only `cover.rs` into streamed tiles with seeded Poisson min-distance scatter and shared tree-clearance mask; add species and scale variation | #7 Poisson scatter; contact-settled rocks guide | Current day capture shows understory on banks and hillsides; count props per tile; watch tile generation time | Background generation, more vertices; keep batched per tile; expect 1–3 ms GPU if overdone |
| 2b | Replace the three embedded tree meshes with a few real conifer/broadleaf silhouettes, or generate them procedurally; bake hemi-octahedral three-view impostors for mid/far trees with normals, depth and crossfade | #8 tree growth, #10 hemi-octahedral impostors | Compare 40–100 m tree lines against reference; check mesh-to-impostor fade, shadows, night relight | Atlas memory 10–30 MB by grid; mid/far triangles drop; risk in capture normals and depth |
| 2c | Replace tile-limited meadow and sparse outer clumps with fixed-population wrapped grass shaped by terrain height and clump fields; add persistent contact state with 0.5–2 s recovery driven by foot positions | #9 wrapped grass instances; velocity contact field in `docs/research-decisions.md` | Walk a trail and stop: blades recover without snapping; stable at 30/60/120 render rates and through a teleport | Fixed vertex budget instead of 100 streamed tiles; overdraw risk at 1920×1200; measure blade count |
| 3a | Near water patch with depth and velocity state, foot/shin momentum injection, spray and foam; keep analytic far surface and mirror | local solver design in `docs/research-decisions.md`; depth-aware refraction guide | Step into stream: wake and waves persist and settle; CFL stability; no seam at patch edge | 1–2 ms CPU/GPU, high complexity; do after character root exists |
| 3b | One weather state resource: sun, moon, cloud cover, wind vector and gust, fog, wetness channels; moving cloud shadows over ground and water | #6 moving cloud shadows; weather state contract from research notes | Cloud slider changes sky area proportionally; shadows drift across valley; one wind direction drives grass, trees and water | One shadow sample per fragment, 0.2–0.5 ms; medium refactor across menu, foliage, water and sky |
| 3c | Offline decimation for heavy local assets with guarded QEM and Taubin smoothing after re-measuring; consider Bevy meshlet LOD only if profile shows vertex or draw-call cost | #12 QEM simplification; Bevy mesh LOD guide | P50/P95 at 1280×800 and 1920×1129; visual silhouette check | Offline tooling first; runtime meshlets are high risk on Adreno |

## 5. Working split for parallel edits

To avoid file collisions between agents on this branch:

- Water work owns `assets/water.wgsl` only.
- Sky/atmosphere work owns `assets/sky.wgsl`, `src/horizon.rs`, and the `atmosphere` fog/sky values in `src/menu.rs`.
- Torch/IK work owns `src/avatar.rs` only.
- Environment work owns `src/forest.rs`, `src/stream.rs`, `src/meadow.rs`, `src/cover.rs` (density and scatter only, no shader edits).

Do not touch `tools/grip.py`. Do not commit. Build and visual checks happen after merging the parallel edits.
