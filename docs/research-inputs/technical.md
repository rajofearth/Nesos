# Nēsos — Technical research pack
**For the implementing coding agent · 22 December 2026**  
**Scope:** native Windows ARM64 game, real-time forest rendering, asset pipeline, invisible LOD/impostors, embodied exploration, interactive vegetation/water, handheld lighting, animation and cinematic presentation. Research and implementation brief; no game source has been modified.

## 0. Start here

Read [Nēsos's repository](https://github.com/rajofearth/Nesos), especially its [engineering notebook](https://github.com/rajofearth/Nesos/blob/main/docs/engineering.md), [art direction](https://github.com/rajofearth/Nesos/blob/main/docs/world.md), [resource map](https://github.com/rajofearth/Nesos/blob/main/docs/resources.md), and [opening](https://github.com/rajofearth/Nesos/blob/main/docs/opening.md). Inspect the user's local checkout before editing; the GitHub snapshot may lag uncommitted work. Preserve the existing world, art direction, user input behavior and source assets unless a verified improvement justifies replacement.

The aspiration is a place worth exploring, not a tech demo that happens to contain trees. At eye level the forest must feel inhabitable, landmarks must be readable, and physical interactions should reinforce the player's presence. A visually indistinguishable faster representation is the goal; no blanket reduction in quality, forced upscaling, obvious LOD transitions, or shortcuts that change gameplay. Do not promise truly invisible approximations without A/B testing.

**Target:** Lenovo IdeaPad Slim 5, Snapdragon X Plus X1P-42-100, Adreno X1-45, 16 GB unified/shared RAM, 1920×1200; 60 FPS is a target, not an achieved result. Rust + Bevy 0.17.3 + wgpu/Vulkan. Respect the repository's native ARM64 path. Existing debug capture ~6 FPS is not a release benchmark.

**First tasks in priority order:** (1) inspect local downloads and release baseline; (2) simplify heavy meshes and prototype impostors in a controlled test; (3) separate the physical player from camera and create an animated biped with foot/hand contacts; (4) implement foliage and water response from a common contact stream; (5) iterate day/night lighting and cinematics. Test each independently before integration.

### Evidence status

- Three supplied videos: full auto-generated caption text inspected for all three; reviewed sampled frames throughout the downloaded official Blender Conference video (23:35). The other two YouTube media download attempts returned HTTP 403, so their contents were researched from the actual captions, creator's docs and source talk coverage rather than a full visual playback. No claim of frame-by-frame review of those two. Timestamps below are approximate navigation anchors, not transcript quotations.
- Native laptop Downloads directory was not accessible from the connected cloud computer. The agent running on the user's laptop must inventory it as the first step; see §3. Repository source and glTF accessors were inspected remotely, not guessed.
- No shaders, new assets, gameplay code or performance improvements have been compiled/benchmarked on the Snapdragon device yet. All suggested values are experiments.

## 1. What the three video references teach

### A. [Imposter Syndrome — BCON26](https://youtu.be/qBPuZ-1StZc) — Thomas R Murphy
[Official conference page](https://conference.blender.org/2026/presentations/4266/); [official downloadable Blender Video copy](https://video.blender.org/videos/watch/a37cfeb7-2fa7-431b-85dc-2e938c87a1b7). Reviewed full English caption text and 25-second sampled frame sheets from the official 480p video.

| Approximate time | Observed subject to study |
|---|---|
| 01:00–03:40 | Drawbacks of geometry reduction and ordinary one-axis billboards; forest example and flipbook atlas. |
| 04:00–06:45 | Shader creates the impression of depth with view/object-space coordinate transforms, camera-facing geometry and six orthogonal bakes. |
| 06:45–09:30 | Shared atlases and relighting, comparisons with discrete multi-angle cards and perspective errors at close distances. |
| 09:30–12:15 | Editable proxy depth, packing, emissions/AO, optional additional physical planes for more credible occlusion/reflections/shadowing. |
| 12:15–14:20 | Joining large numbers of proxy objects; his specific Blender render experiments. |
| 14:20–18:40 | Headless or interactive baking, export to Unity/Godot and hand adjusting proxy depth. |
| 19:30–23:35 | Camera-facing coordinate/scale considerations, Q&A and real versus proxy examples. |

**Important:** A one-face Blender quad is normally two GPU triangles. A shared atlas/material makes batching possible, not a guarantee of one draw across every tile, pass and shadow. The speaker's performance numbers refer to his renderer/scenes, not Bevy or Adreno.

### B. [How I accidentally made a studio pipeline tool for Blender!](https://youtu.be/ofTjypijLEU) — Thomas Murphy
Full caption transcript exported from the actual YouTube page; creator's product documentation reviewed.

| Approximate time | Observed subject to study |
|---|---|
| 00:00–01:56 | Why standard billboard, crossed cards and discretely sampled impostors differ. |
| 01:56–03:17 | Nacho Time shared atlas, camera-facing approximation, editor and static/dynamic LOD generation. |
| 03:17–04:20 | Threshold and shading/texture quality choices. |
| 04:20–06:25 | Game pipeline motivation, atlas pressure, orthographic view artifacts, six-direction perspective reconstruction. |
| 06:25–07:50 | Sliced parallax for non-boxy shapes and authoring workflow. |

Creator's [marketplace documentation](https://superhivemarket.com/products/imposter-cards-nacho-time) and [Gumroad documentation](https://feral3d.gumroad.com/l/wwicoj) describe supporting material channels, texture packing and export features. The exporter is for Blender/UPBGE, Unity and Godot; **no verified Bevy exporter**. Marketplace pricing/features vary by tier; do not buy without approval. Ordinary GLB export cannot transport arbitrary Blender shader nodes; reproduce the runtime shader in WGSL. Learn the algorithm, do not copy an unlicensed add-on.

### C. [Crimson Desert Devs Reveal How Their Open World Works](https://youtu.be/2FWbZEoYJ1Y) — Next Level Game Art
Full original English auto-generated captions inspected. This is a secondary commentary video about the Pearl Abyss Gamescom Dev 2026 talks, not a released source-code implementation. The speaker names are Geuntae Ahn, Jinhwan Kim and Jinho Yoon, confirmed by the [official conference session](https://bizcommunity.gamescom.global/event/gamescom-biz-2026/planning/UGxhbm5pbmdfNDUwMDg0NA%3D%3D%C2%A0). The referenced [4Gamer conference coverage, with slides](https://www.4gamer.net/games/484/G048495/20260826050/) is a valuable companion. [Future GDC 2027 rendering session](https://schedule.gdconf.com/session/rendering-crimson-desert-building-a-real-time-dynamic-open-world/924062) is listed but has not happened as of this document.

| Approximate time | Topic in the video |
|---|---|
| 00:00–02:30 | Environment readability; deliberately varied density and clear travel routes. |
| 03:30–04:30 | Build representative authored samples, then extract and automate placement rules. |
| 04:30–06:00 | Far/near landmark silhouette, walkable sightlines, eye-level playtesting. |
| 06:10–07:40 | Spatial/resource streaming, asynchronously available LODs and proxies. |
| 07:40–09:15 | GPU vegetation, shared environment conditions, near simulated water and distant flow, common physical contact information. |
| 09:15–11:40 | Layered terrain, reusable cliffs, biome-controlled placement, sector and proxy level production. |
| 12:30–13:35 | Authoring and iteration lessons. |

**Apply rather than clone:** Nēsos does not need a 200 km² world, giant streaming grid or ray-traced global illumination. Use the principles at its 500×500 m playable scale. Different biome rules, local simulation bubbles and shared world state should be designed for our existing island. Prototype a hand-authored clearing first; use its successful visual and gameplay features as generator inputs.

## 2. Repository audit (remote snapshot)

- [Cargo.toml](https://github.com/rajofearth/Nesos/blob/main/Cargo.toml): exact dependency Bevy 0.17.3.
- [src/main.rs](https://github.com/rajofearth/Nesos/blob/main/src/main.rs): `walk()` moves the camera transform directly with yaw/pitch and 3.4/7.5 m/s walking/sprinting, samples terrain height, pushes out of tree positions and prevents entering water deeper than the current cutoff. No skeleton, separate player/capsule or physical footsteps. Terrain and forest spawned on startup; camera has `NoIndirectDrawing` and disabled MSAA. Do NOT remove the workaround until capabilities and stability have been tested.
- [src/forest.rs](https://github.com/rajofearth/Nesos/blob/main/src/forest.rs): procedural trees, grass and rocks are generated into chunk/material mesh buckets, with position/normal/UV/index arrays. `add_grass_tuft()` already constructs blade base, mid and tip. No per-blade interaction data/deformation.
- [src/world.rs](https://github.com/rajofearth/Nesos/blob/main/src/world.rs): sampled height/river functions, terrain tiles, 65 placed boulder instances and up to 42 botanical props from reusable glTFs. Good source for terrain depth and biome placement.
- [assets/water.wgsl](https://github.com/rajofearth/Nesos/blob/main/assets/water.wgsl): procedural value noise slopes and analytic treeline/sky proxy, fixed transparent plane. No input from character, flow momentum, scene reflections or Bevy's direct local lights. Water material currently bypasses the ordinary lit PBR path.
- [src/metrics.rs](https://github.com/rajofearth/Nesos/blob/main/src/metrics.rs): OS and frame metrics; one-second HUD is not a per-frame profiler.
- [docs/engineering.md](https://github.com/rajofearth/Nesos/blob/main/docs/engineering.md) reports previous DX12 indirect drawing assertion/device loss and Vulkan validation concerns. Treat those as diagnostic history, not grounds for globally disabling graphics optimizations forever.

### Actual imported geometry from the repository

Counts computed from the glTF JSON primitive index/accessor counts (sum of unique declared triangle-list primitives, not runtime rendered triangles, and not duplicated scene instances).

| Asset | Triangles | Declared vertex count | Material notes | Priority |
|---|---:|---:|---|---|
| assets/rocks/fir_sapling/fir_sapling.gltf | 433,021 | 515,299 | 3 meshes, 2 opaque materials, ~21.7 MB binary | **Highest**: simplified geometry first, investigate leaf/twig alpha/material; distant multi-view proxy |
| assets/rocks/boulder_01/boulder_01.gltf | 66,122 | 67,042 | 1 opaque material, ~2.94 MB binary | **High**: repeated 65 times; simplified rocks with baked normals, plus proxy only if better |
| assets/rocks/fern_02/fern_02.gltf | 6,232 | 4,337 | 4 meshes, 1 masked material | Merge where legal, preserve leaf silhouettes, interaction close to player |

65 boulders would represent ~4.30 million unique-index-derived triangle instances if all were drawn once at full detail. Culling and render passes change real totals. Fir sapling alone may exceed the geometry required for a whole foreground scene. **Do not judge by number of files or triangle count alone:** alpha overdraw, mesh chunk bounds, shadow complexity, shader cost and texture residency matter.

Textures present in the repo: `forest_ground_04.png`, `coast_sand_rocks_02.png`, `rock_face_03.png`, `bark_brown_02.png`, `bough.png`, plus 1K glTF diffuse/normal/ARM maps. Existing ground textures are stated as 2K diffuse in project docs; verify actual dimensions. The existing three glTF assets and source textures are documented as [Poly Haven CC0](https://polyhaven.com/license). Retain their source provenance.

## 3. Required agent task: inspect the Windows Downloads assets

The remote audit cannot see the owner's local Downloads folder. The coding agent on Windows must do this itself before choosing assets, not assume the existing procedural assets are the best available.

**Read-only inventory example** (start with relevant asset file types and archives; do not read unrelated personal files, move, delete or overwrite anything):
~~~powershell
$downloads = Join-Path $HOME 'Downloads'
$ext = '.blend','.glb','.gltf','.fbx','.obj','.usd','.usdc','.usdz','.dae','.abc','.bin','.png','.jpg','.jpeg','.tga','.tif','.tiff','.exr','.hdr','.ktx2','.dds','.webp','.zip','.7z','.rar'
Get-ChildItem -LiteralPath $downloads -Recurse -File -ErrorAction SilentlyContinue |
  Where-Object { $ext -contains $_.Extension.ToLowerInvariant() } |
  Select-Object FullName,Length,Extension,LastWriteTime |
  Sort-Object FullName
~~~

Use Windows's actual Known Folder path if Downloads was relocated. Inspect only candidate game assets; list archive contents before extraction, reject unsafe path traversal, extract in a dedicated work directory. Blender files/add-ons can contain scripts, so inspect with auto-execution disabled and do not run unknown scripts. Avoid downloading again if the local copy is good.

For each candidate record: asset/pack name, author, origin/license/attribution and redistribution restrictions, model format, dimensions/units, axis/pivot, triangle/vertex count per primitive, mesh and material count, skin/bones/animations, LODs, collider presence, texture maps/dimensions/colorspace, alpha mode/coverage, disk size and expected GPU footprint. Look at renders from multiple directions. Assign a usage:
- **Trees:** near hero (trunk/bark/branch detail), medium simplified instance, far impostor; keep deterministic species IDs and interaction colliders. Prefer good silhouette diversity over indiscriminate density.
- **Grass, ferns, shrubs:** rooted blade/frond mesh for near touch bending; lower-cost far patches. Check opacity maps and overdraw.
- **Rocks, cliffs, driftwood:** decimated opaque mesh with normals plus separate collision; author river/shore rock clusters. Preserve silhouette and blend material into terrain.
- **Ground/water/vegetation PBR materials:** check whether downloaded textures include normals, AO, roughness, height and tileability; replace diffuse-only assets if the new set visibly improves realism and fits memory. Avoid recoloring good source assets into generic muddy tones.
- **Characters, hands, props:** select a properly rigged humanoid (or rig an approved base), handheld flashlight and flame torch models, clips and grip. Test at close-eye distances.
- **Sky/HDRI/clouds/audio:** verify provenance and use for measurement/reference, not uncontrolled high-cost assets.

Create `assets/source_manifest.csv` or JSON with relative path, checksum, origin, license, selected LODs and import decisions. Store originals separately from derivatives. **Only replace current assets after comparison screenshots and release profiling show better art/performance or a clear workflow win.** Preserve user originals and existing source files; no destructive migration.

### Conversion pipeline
1. Normalize units, pivot, transforms, normals, UVs, tangent space; set glTF 2.0 material channels correctly. Keep source scene, export processed GLB separately.
2. [Blender glTF exporter](https://docs.blender.org/manual/en/5.0/addons/import_export/scene_gltf2.html), [Khronos glTF spec](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html), [meshoptimizer](https://github.com/zeux/meshoptimizer), [gltfpack instructions](https://github.com/zeux/meshoptimizer/blob/master/gltf/README.md). Try geometry simplification, vertex-cache/overdraw optimization, sensible packing, and LOD normal baking. Do not simplify skinned topology or skin weights without deformation checks.
3. Use mipmaps, right-size textures by projected pixels, base color/emissive sRGB, data normal/roughness/AO/depth linear. Evaluate KTX2/BasisU using [Khronos KTX](https://www.khronos.org/ktx/) and gltfpack `-tc`; confirm exact Bevy loading feature and adapter-supported GPU formats first. PNG size is not decoded GPU memory. As example, 2048² RGBA8 with complete mip chain is ~21.3 MiB uncompressed; several such maps multiply memory cost. Preserve alpha coverage and normal quality across MIPs.
4. Export simplified meshes, collision proxies, material/texture atlases, and stable metadata separately. Avoid GPL/unknown-license code or art redistribution unless appropriate terms confirmed. Use the validated [Poly Haven](https://polyhaven.com/) source as alternative, [Mixamo](https://helpx.adobe.com/creative-cloud/help/mixamo-rigging-animation.html) as humanoid/animation authoring option with [terms guidance](https://helpx.adobe.com/creative-cloud/faq/mixamo-faq.html), [Humanoit](https://github.com/azakhary/humanoit) as existing research lead.

## 4. Impostor and LOD rendering experiment — preserve visual quality

**Do not use one technique for all assets.** Start with opaque rocks and dense fir sapling; also make a mature tree proxy from the existing procedural generator. Use near complete geometry where close contact and parallax matter. For more boxy objects test the six-direction pseudo-3D plane concept from Nacho Time. For organic foliage compare upper-hemisphere octahedral impostors and simplified geometry. Choose the cheaper representation that passes visual tests rather than the lowest triangle count.

Key literature/source:
- [Ryan Brucks, Octahedral Impostors](https://shaderbits.com/blog/octahedral-impostors/) and [example baker source](https://github.com/ictusbrucks/ImpostorBaker).
- [Epic official Impostor Baker](https://dev.epicgames.com/documentation/unreal-engine/impostor-baker-plugin-in-unreal-engine): hemisphere/full sphere/billboards, batch bakes and material setup, other-engine reference only.
- [Arycama: Impostor Baking and Rendering](https://arycama.github.io/2024/10/05/Imposters.html): projection, blending neighboring views, depth reconstruction and relighting.
- [Thomas Murphy's Blender Conference talk](https://youtu.be/qBPuZ-1StZc) and creator docs in §1.
- [Ghost of Tsushima procedural grass](https://gdcvault.com/play/1027033/) and [large-world vegetation renderer](https://gdcvault.com/play/1027352/Samurai-Landscapes-Building-and-Rendering).

### Offline bake contract
For a test asset bake neutral material information with identical projection, origin, bounds, each view's camera basis and transparent background. Base-color/alpha (not baked directional shadows), normal in asset-local space, roughness/metallic/AO, linear depth, optional emission. Store original dimensions, orthographic extent, proxy plane/pivot, atlas/array rects, per-view directions, capture scale, per-view depth range and alpha cutoff. Keep padding/gutter and valid mips. Do not include background color in transparent-edge samples. Preserve maps at different resolutions where appropriate.

Candidate A: six orthogonal face textures (±X, ±Y, ±Z) packed into a shared atlas with configurable proxy depth; runtime camera-facing quad carries the per-object bounds, sample coordinates and orientation. Approximate the view ray's intersection with virtual object-local planes, select visible nontransparent intersections with closest positive ray parameter. Basic ray-plane derivation (independent of the proprietary shader):
~~~text
ray = origin_local + t * direction_local
t = dot(plane_center - origin_local, plane_normal) / dot(direction_local, plane_normal)
hit = origin_local + t * direction_local
uv = project_on_plane_basis(hit - plane_center) / plane_extent + 0.5
~~~
Reject near-zero denominator, negative t and out-of-bounds UV. Resolve depth and alpha; additional plane/slice or depth samples may be needed. This is a conceptual reconstruction, **not** a claim to replicate Murphy's shader exactly. His tool is an authoring reference, not an already available Bevy runtime.

Candidate B: octahedral or hemi-octahedral directions sampled in world/object space; test 8×8 and 12×12 grids, use three neighboring directional views blended/reprojected; test one versus three samples to quantify tradeoffs. For overhead views use suitable hemisphere coverage. Decode normals into a consistent local basis before transforming to world and relighting. Optional reprojected depth needs consistent scene depth and shadow passes; if expensive, use a low-poly shadow proxy with alpha mask. Never let sun angle, flashlight direction or material response become baked into a fixed daytime color.

Use a real two-triangle quad only where correct; improved silhouette mesh is valid if it reduces transparent overdraw. Alpha cutout/depth writing, texture coverage-preserving mips, and sorting are critical for forest density. Use camera/object transforms including nonuniform scale safely. Test zero/near-parallel direction, rotations and top/bottom angle. Ensure silhouettes don't jump when circling a tree or approaching a large rock.

Bevy sources, pin **v0.17.3**:
- [Custom vertex attributes](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/shader_advanced/custom_vertex_attribute.rs), [corresponding shader](https://github.com/bevyengine/bevy/blob/v0.17.3/assets/shaders/custom_vertex_attribute.wgsl), [ExtendedMaterial](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/shader/extended_material.rs).
- [Custom shader instancing](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/shader_advanced/custom_shader_instancing.rs) and [compute render graph](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/shader/compute_shader_game_of_life.rs). Verify exact file names and build on tagged branch. Bevy 0.17 differs from newest examples.
- [Bevy 0.17 release notes](https://bevy.org/news/bevy-0-17/) for features/capability differences. [wgpu](https://github.com/gfx-rs/wgpu) backend docs. Keep a simple chunked CPU fallback if GPU indirect draw is unstable on Adreno.

Use offline Blender bake tooling or headless script; material assets generated with manifest metadata and a custom shader. A shared atlas should not force the entire world into memory: consider per-biome atlas pages/texture arrays, stable IDs, limited simultaneously visible pages. Reuse instances; batches should remain spatial chunks with sensible culling bounds. A single continent-size mesh can defeat culling. Use GPU-driven visibility only if native driver test passes, otherwise batched chunks and CPU visibility.

### LOD ladder (initial test, meters are not final thresholds)
| Distance example | Representation |
|---|---|
| 0–20m | full near mesh, detailed trunk, normal maps, localized collision and bend |
| 20–80m | simplified geometry with normals, affordable wind |
| 80–250m | baked low-poly mesh/instance or tested proxy |
| 250m+ | multi-angle impostors; distant canopy/terrain proxies beyond playable area |

Scale relative to projected size rather than fixed distances only. Preserve transitions with shared pivot and lighting, hysteresis and short dither crossfade (or choose hard switch only below perceptible error). Avoid having both LODs cast two shadows during fade. Avoid temporal shimmering under flashlight. Keep tree identity, collision, cut/destroyed state independent of the representation. Distant proxies of altered regions must update rather than resurrect destroyed objects. Actual far playable objects/horizon constraints must reflect current game design.

## 5. World-building: Crimson Desert ideas scaled to Nēsos

Write a sample-driven biome definition, not a hard-coded density flood. Author a representative 30×30 m forest clearing, footpath/river bank, rocky cliff and shoreline. At eye level, establish near layers (grass, ferns, moss), middle layers (trunks, trees, rocks), far layers (canopy and landmark). Reserve contrast and quiet zones. Sightlines along a bend toward a lit clearing, ridge or waterfall communicate where to explore instead of minimap arrows.

Define placement rule inputs: deterministic seed, altitude, slope/normal, river distance, moisture, canopy coverage, spacing/exclusions, path width, region tag, assets, relative density, size/rotation variation. Use existing height and river functions and [Hesiod](https://hesiodengine.com/) or [source](https://github.com/ottolink-dev/Hesiod) for offline masks/erosion if beneficial. A terrain spline edit should preserve procedural provenance; layer terrain controls before placement. [Terrain3D](https://github.com/TokisanGames/Terrain3D) and [bevy_terrain](https://github.com/kurtkuehnert/bevy_terrain) are references, not dependency requirements. Heightfields cannot do arbitrary overhangs; blend modular cliff meshes into terrain materials. Preserve distinct landmark silhouette at far and near distance.

Separate content from runtime: stable sector IDs, seed-authored placement + explicit author overrides, buffered load/unload radii, background CPU generation and bounded upload work, asynchronous readiness before switching visible representations. Prioritize viewing direction and reachable paths. Keep fallback LOD until replacement loaded; cache textures and meshes by ID. For this small island, measure whether streaming adds benefit before rebuilding generated chunks. For much farther visible terrain use baked proxy meshes integrated into horizon; do not enlarge world just to imitate another game.

Common environment resource: time of day, sun/moon directions, weather intensity, cloud coverage, humidity, wetness, wind vector and gust field, water level/flow. Pass these to sky/fog/light, terrain wetness, foliage, torch flame, particles, water and audio. Lighting and physical response must agree; do not implement separate unrelated timers.

## 6. Character architecture, animation, IK and cinematics

**Core:** replace camera-as-character with PlayerRoot (capsule/velocity/yaw/controller), independently pitchable CameraPivot, CharacterRig and equipped-item sockets. A single physical skeleton and world light, not separate gameplay objects for different camera views.

~~~text
PlayerRoot [resolved locomotion, capsule, ground state]
├─ CameraPivot [yaw/pitch, first-person eye / third-person orbit]
└─ CharacterRig [armature, AnimationPlayer/Graph, hips/spine/legs]
   ├─ Foot.L / Foot.R [contact queries]
   └─ Spine -> UpperArm.R -> Forearm.R -> Hand.R
      └─ HoldSocket [canonical calibrated grip]
         └─ Torch OR Flashlight
            └─ FlameTip OR Lens [world light + VFX]
~~~

Implement velocity-based blend (idle/walk/run/sprint/wade), clip timing and foot locking, pelvis height changes on uneven ground, IK feet aligned to terrain/rock normals. Use actual resolved velocity after collision, not key input. Fix acceleration/deceleration in fixed simulation tick; render interpolation; camera should not inherit exaggerated head-bone oscillation. Use a stable eye anchor, softened head bob, user-adjustable reduced motion. Third-person orbit should follow torso/camera target, interpolate yaw, collide/shorten boom against obstacles. If first-person full body clips excessively, add a separate arm view model at fixed FOV and use identical pose/phase plus one physically correct world light; do not shadow from duplicate meshes. Mark world camera explicitly in queries; current `Single<... With<Camera3d>>` assumes only one.

Hand pose: grip modeled/posed in Blender. Export glTF skinned asset and baked animation actions; runtime aiming/foot placement not Blender constraints. Keep realistic two-bone arm chain, pole target/elbow direction, reachable workspace, shoulder/spine limited aim offsets and wrist rotation. Solve base pose, additive torso/hold pose, hand/foot IK, socket sync, then transforms/lighting. No hand teleport, elbow flips, foot skate or clipping. Moving camera drives desired aim; motion inertia and footsteps modulate target position, arm solves it. Avoid a second independent light wobble.

- [Bevy 0.17.3 animated mesh](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/animation/animated_mesh_control.rs), [animation masks](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/animation/animation_masks.rs), [animated mesh events](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/animation/animated_mesh_events.rs), animation graph/clip events. Use foot contact events then verify actual foot world transform and terrain overlap.
- [bevy_mod_inverse_kinematics](https://github.com/Kurble/bevy_mod_inverse_kinematics): **0.10** compatible with Bevy 0.17; [right-hand example](https://github.com/Kurble/bevy_mod_inverse_kinematics/blob/master/examples/skin_mesh.rs) demonstrates arm following an effector. Check crate version source; upstream master may target later engine. [Blender IK](https://docs.blender.org/manual/en/5.0/animation/constraints/tracking/ik_solver.html), [glTF export](https://docs.blender.org/manual/en/5.0/addons/import_export/scene_gltf2.html).
- [Bevy first-person view model](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/camera/first_person_view_model.rs), [orbit camera](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/camera/camera_orbit.rs), [Epic foot placement IK explanation](https://dev.epicgames.com/documentation/en-us/unreal-engine/ik-setups?application_version=4.27), [aim offset](https://dev.epicgames.com/documentation/unreal-engine/aim-offset-in-unreal-engine). UE documentation illustrates techniques, not Rust code.

### Cinematic test and visual direction
Make the gameplay itself beautiful. Test a small continuous shot: player reaches shore, enters the tree line, moves from warm daylight to blue dusk, crosses water, spots an inviting landmark. Third-person optional cinematic orbit/over-shoulder, first-person primary interactive flow. Purposeful camera height, focal length and smooth movement; no excessive shake, forced lens flare, or fake fog hiding poor assets. Bake authored sequences using same rig/lighting and blend back to player control, no duplicate story/UI. Create replayable deterministic camera paths from landmarks for before/after benchmark screenshots (record transforms, FOV, time, seed). Reference [Firewatch's developer level-design talk](https://gdcvault.com/play/1023556/Level-Design-Workshop-Building-Firewatch), and original Nēsos world/terrain images (private references in docs; don't redistribute without rights).

## 7. Handheld torch and flashlight — both, not camera-mounted effects

Equip in right hand. Idle breathing and relaxed finger grip; walking alternating sway timed to actual footfalls; running raises wrist/bends elbow and increases bounce/torso lean; turning incorporates a damped spring/limited lag; stopping settles. Near walls retract hand and beam instead of poking through geometry. Make spring frame-rate independent (fixed-step or exponential/critical damping). A flashlight aims toward camera ray hit (or far target if no hit) but beam originates at the final lens, with slight bounded physical lag. For a flame torch, maintain a comfortable raised grip with natural wrist rotation; it is a point source, not a spotlight.

**Flashlight:** one shadow-casting `SpotLight` from lens, local -Z direction, initial inner half-angle 12°, outer 25°, range 20–30m. Tune intensity/exposure by comparison, hot center and soft falloff using `SpotLightTexture` light cookie. Physically occlude by trees/rocks and water glints; optional `VolumetricLight` + local fog on higher settings, do not fake opaque cone. Beam and flashlight geometry should agree at every frame. No random blinking.

**Torch:** one warm `PointLight` parented to FlameTip. Initial artistic values: intensity 1200 lm, range 9m, radius 0.08m, warm rgb ~1/.60/.27; adjust in dark clearing, these aren't measured. Continuous band-limited flicker affecting flame emissive/glow and light intensity coherently; no random frame-by-frame jitter. Flame cards/flipbook or procedural shader with core, edge and embers; flame bends backward under airflow, smoke follows slower buoyant flow, detached embers stay world-space. Avoid blending/culling artifacts and excessive additive white light. No prelit baked flames on a hand. A cheap emissive flame plus one light is preferable to many lights. Spatial soft crackle and footfall sound. Test when running/turning/stopping and close to water.

[Bevy PointLight](https://github.com/bevyengine/bevy/blob/v0.17.3/crates/bevy_light/src/point_light.rs), [SpotLight](https://github.com/bevyengine/bevy/blob/v0.17.3/crates/bevy_light/src/spot_light.rs), [light texture example](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/3d/light_textures.rs), [lighting](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/3d/lighting.rs), [volumetric fog](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/3d/volumetric_fog.rs), [Hanabi GPU particles 0.17](https://docs.rs/crate/bevy_hanabi/0.17.0) (test compatibility + actual adapter cost, CPU particles for small quantities are a good fallback).

### Visual reference links (reference, not licensed game art)
- First-person flame: [Kingdom Come Deliverance II, rainy forest](https://static1.millenium.org/articles/5/42/16/25/%40/1824363-capture-01042025-151556-full-1.jpg) ([source](https://www.millenium.org/guide/421625.html)); [The Forest, improvised flame](https://theforestmap.com/assets/img/crafting/burningweapon.jpg).
- Third-person flame: [Hellblade II](https://www.techtudo.com.br/review/2024/05/review-hellblade-2-jogo-tem-graficos-de-filme-e-imersao-sonora-angustiante-edjogos.ghtml); [Elden Ring forest torch screenshot](https://storage.ghost.io/c/50/c6/50c61f91-0165-4605-93bc-f8598149e466/content/images/2025/02/20220218093523_1-e1645572983320.jpg) ([source](https://gamingtrend.com/reviews/elden-ring-review-tarnished-glory/)); [A Plague Tale: Requiem](https://images.pushsquare.com/7636189e2c013/1280x720.jpg).
- First-person flashlight: [Blair Witch official 4K woods](https://www.youtube.com/watch?v=9eS3ZRAwoGg), [flashlight screenshot](https://attackofthefanboy.com/guides/blair-witch-how-to-use-the-flashlight-and-put-it-away/); [Sons of the Forest flashlight screenshot](https://techraptor.net/gaming/guides/sons-of-forest-flashlight-guide).
- Third-person flashlight: [Alan Wake dark woods](https://www.worldofleveldesign.com/categories/level_design_tutorials/images/024-alan-wake-guide-player-07.jpg), [Alan Wake II gameplay reference](https://pliki.ppe.pl/storage/72016ba6b10e0c8c896e/72016ba6b10e0c8c896e.jpg).
- Study foreground scale, beam profile, lighting/shadow movement, hand pose and dark atmosphere. These references do not all use the exact specified right-hand grip; author our own right-hand placement. Do not reuse images as textures or assets.

## 8. Interactive grass, branches and vegetation

Build a shared contact format, e.g. world position, swept segment from previous position, capsule radius, contact surface/type, velocity, direction and force proxy, action state, timestamp. The animation system resolves actual skeleton positions and then publishes interactions. Use the same stream for grass, water, sounds, particles, persistent nearby prop state. A camera alone should never create physical footsteps or vegetation touches.

Grass currently has chunked geometry; keep this. Introduce per-vertex root position (same for a blade) + normalized root-height (0..1). Shader computes smooth displacement increasing toward tip: wind + interaction displacement weighted by height². Compute direction away from nearest points on swept leg/body capsule, distinguish grass compression and directional bend. Update normals, shadows and depth passes consistently; conservatively expand culling bounds for deformation.

Persistent local interaction field: small world-aligned 2D texture storing horizontal bend vector and compression; stamp contact swept positions/feet, decay exponentially or damped spring. As player moves, scroll/recenter by whole cells and preserve overlap. Recover over ~0.5–2s as artistic starting point, not uniform global timer. Larger stems/ferns use cheap nearby spring/pivot or selected bone animation. Distant grass uses ambient wind from shared resource and reduced detail. No per-blade ECS entity or rigid body simulation; preserve mesh batching, LOD and alpha coverage. Use contact shadows, sound, rustle and small leaf/dust particles only when touched.

References: 
- [Sucker Punch procedural grass GDC](https://gdcvault.com/play/1027033/), [wind GDC](https://gdcvault.com/play/1027124), [Samurai Landscapes](https://gdcvault.com/play/1027352/Samurai-Landscapes-Building-and-Rendering).
- [GPU Gems waving grass](https://developer.nvidia.com/gpugems/gpugems/part-i-natural-effects/chapter-7-rendering-countless-blades-waving-grass), [GPU-generated wind animations for trees](https://developer.nvidia.com/gpugems/gpugems3/part-i-geometry/chapter-6-gpu-generated-procedural-wind-animations-trees).
- [GDC force-map example slide 129](https://media.gdcvault.com/GDC%2B2022/Speaker%2BSlides/Resurrecting%2Ba%2BClassic_Todisco_Kevin.pdf#page=129).
- [Interactive grass shader project](https://github.com/charliebratches/Grass-Shader), [compute texture interaction/indirect rendering example](https://github.com/EricHu33/UnityGrassIndirectRenderingExample) (Unity code concept; verify license).
- Existing resources [Meadow](https://webgpu.toys/meadow/), [ProceduralGrass](https://github.com/AntonBertelsen/ProceduralGrass) are relevant for compute/instancing, wind and LOD. Bevy extended material, custom vertex attributes and GPU compute links in §4.

## 9. Water with real displacement and gameplay coupling

**Problem:** existing ocean/river plane looks animated but its procedural ripples cannot respond to player position. It has no true depth/velocity state. A physical interacting surface with a depth/drag-aware player is the goal. Do not implement full-volume Navier–Stokes for whole island or use decals as the entire solution.

### Layered solver approach
1. Keep distant analytic wave field and terrain-dependent flow map. Add a small subdivided local near-water mesh in a world-aligned patch centered near player only when water is visible/in range; blend displacement/normal into far water at edges. Avoid overlapping z-fighting.
2. First controlled experiment: a CPU or GPU heightfield wave solver with two height states and fixed timestep. Compare wave damping/propagation and impact. Example discrete update h_next = 2h - h_prev + c² dt² Laplacian(h) minus damping; for explicit 2D equal grid spacing, obey CFL c*dt/dx <= 1/sqrt(2). Test stability under hitches. It models local waves, not horizontal transport. Use it as baseline, then actual **shallow-water/virtual-pipe solver** with depth and horizontal velocity or directional flux over uneven bed for wading and currents. Bed from world::height, near-shore wet/dry mask, damp patch boundary; preserve overlap on integer-cell recenter. Try 128² vs 256² and measure; grid dimensions/resolution selected using size of gestures/legs and current water reach.
3. Each foot and shin capsule injects displacement/momentum based on submerged volume change and motion relative to water. Use current and previous colliders; stop injecting when idle. Running increases physical wake/splash, not a uniformly bigger ring. Ground/rocks block flow. Add airborne splash particles at surface impacts, detached world-space foam/embossed trail advected by flow and decaying. Heightfield cannot represent overturning breaking waves so use small 3D particles where credible.
4. Displace real vertices from simulated height and recalculate normals from spatial derivatives. Combine with fine waves. Water shading: depth-based absorption/color, Fresnel, refraction using depth/scene buffer if supported, terrain reflected at grazing angles, selective reflection quality. Ensure flashlight and torch contribute using a PBR-compatible water material or explicit real lighting/shadow integration; existing custom sky/sun math isn't enough. Match shore wetness and material; ocean reflection and inland river are different.
5. Player feedback: classify dry, ankle, knee, waist/deep, swimming states from surface and bed depth, not just absolute world y. Grounded player walks against increasing drag; use slower stride, knee lift and foot IK; swimming uses buoyancy/current and camera behavior. Keep hand torch/flashlight appropriately above water where feasible; wetness fades on exit. Change footstep sounds. Don't claim fully accurate fluid physics; aim believable consistent response. Existing water-depth movement block at roughly -0.65 needs deliberate replacement.
6. Keep CPU coarse depth/flow for character/rigid-body interactions (or use an independently updated low-res CPU grid), GPU detailed surface for visuals. Avoid synchronous GPU readback every frame. If CPU and GPU use differing resolution, align boundaries/inputs and quantify mismatch. GPU ping-pong state textures or buffers, no read/write same state concurrently. Add debug height, velocity, impact and flux views.

### Strong implementation references (priority order)
1. [Campo Santo: In the Valley of Gods interactive wading, dev article + GIFs](https://blog.camposanto.com/post/171934927979/hi-im-matt-wilde-an-old-man-from-the-north-of). Developer Matt Wilde describes skeletal-volume contacts, depth/velocity simulation and layering the water material. Most relevant production reference.
2. [Allan Bishop's interactive water](https://www.allanbishop.com/2022/08/17/interactive-water-simulation-in-unity/) explains implementing surface flux/pipe model, rigid-body coupling, colliders, CPU/GPU strategies and optics.
3. [Timo Kellomäki dissertation, Large-Scale Water Simulation in Games](https://researchportal.tuni.fi/en/publications/large-scale-water-simulation-in-games/), [rigid body interaction paper](https://onlinelibrary.wiley.com/doi/10.1155/2014/580154), [fast methods for games](https://researchportal.tuni.fi/en/publications/fast-water-simulation-methods-for-games/).
4. [Evan Wallace interactive heightfield demo](https://madebyevan.com/webgl-water/) and [water.js](https://github.com/evanw/webgl-water/blob/master/water.js); [WebGPU port with WGSL](https://github.com/jeantimex/webgpu-water), [live demo](https://jeantimex.github.io/webgpu-water/). Wave propagation and sphere displacements are good first steps, not a complete flow-based wading system.
5. [GPU Gems water animation and lighting](https://developer.nvidia.com/gpugems/gpugems/part-i-natural-effects/chapter-1-effective-water-simulation-physical-models), [real-time 3D fluid discussion](https://developer.nvidia.com/gpugems/gpugems3/part-v-physics-simulation/chapter-30-real-time-simulation-and-rendering-3d-fluids) and [Epic shallow-water implementation tutorial](https://dev.epicgames.com/community/learning/tutorials/Ddwx/unreal-engine-shallow-water-simulation-with-niagara-fluids).
6. [Bevy 0.17.3 ping-pong compute](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/shader/compute_shader_game_of_life.rs), [PBR extension material](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/shader/extended_material.rs), existing [WateryJS](https://github.com/maxliebscher/WateryJS). Translate bindings to native Bevy; don't paste WebGL or Unity code.

## 10. Atmosphere, weather, lighting and performance

Build coherent day/night and weather from one `WorldWeather` state. Existing sky is baked vertex colors with fixed sun, current water has fixed daylight sky proxy and DistanceFog haze; adapt all together. Start with a shared dynamic sun direction, sky gradient/atmosphere, moonlight, cloud-shadow field and local mist. Check Bevy 0.17 atmospheric scattering example [atmosphere.rs](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/3d/atmosphere.rs), [volumetric fog](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/3d/volumetric_fog.rs), [lighting example](https://github.com/bevyengine/bevy/blob/v0.17.3/examples/3d/lighting.rs), and the existing [Cloud Lab](https://github.com/luigi-rosso/cloud-lab-rive) source. Choose thin volumetric only when visible, inexpensive low-frequency cloud/layer texture first, shared wind for grass, fire smoke, particles and precipitation. Wet surfaces get darker diffuse and shinier roughness; dry over time. Clouds/sky drive appropriate dusk, dawn, reflected water tint and exposure. Avoid all-black flat vegetation or overly saturated artificial bloom. Preserve physically credible light direction; use selective shadow distance/cascades and appropriate texture residency. Never assume a desktop RTX renderer's effects are affordable on Snapdragon.

## 11. Implementation modules and experimental files (agent may refine)
Keep existing files, introduce small independent modules/plugins and run in a feature-gated test scene first:
~~~text
docs/research/                    # this document + measured findings
tools/audit_assets.ps1            # read-only inventory with provenance
tools/bake_impostors.py           # verified Blender headless authoring
assets/processed/<asset-id>/      # derivative GLB / material maps / metadata
assets/shaders/impostor.wgsl
assets/shaders/foliage_interaction.wgsl
assets/shaders/water_solver.wgsl
assets/shaders/water_surface.wgsl
src/player/{controller,animation,ik,camera,equipment}.rs
src/environment/{weather,contact,foliage,water}.rs
src/rendering/{lod,impostor,streaming,metrics}.rs
~~~
Names are suggestions, not a mandated restructure. Do not build the entire engine at once or remove an existing working implementation. Always preserve baseline and provide per-feature enables for measurement. Generate test data first and review imagery before scaling.

## 12. Verification and release measurement (non-negotiable)

- Baseline on user's Snapdragon plugged in, same power settings, backend and 1920×1200 native resolution. Existing `./play.ps1 -Release` and `./verify.ps1 -Release` useful; latter only launch/capture, not sustained performance. Record git commit, adapter/driver, OS, settings, CPU/GPU frame time, median/p95/p99, worst stalls, actual drawcalls and submitted primitives per pass, texture/resident memory and process working set. Use per-frame histogram; use GPU timestamp queries only when adapter supports them.
- Compare baseline vs mesh-only optimizations vs camera-facing proxies vs octahedral proxies in identical static and moving scenarios. Toggle each feature independently; note vertex savings vs overdraw/fill/shader and texture costs. A faster low-poly geometry result is better than a slow impostor. Test native and resolution sweep for diagnosis without claiming upscaled native. Visual compare paired captures from identical seed, camera, time, lighting; inspect motion and transitions, not still screenshots alone. Randomized A/B walk test for perceptibility. Confirm no near foliage/rocks disappear or pop, no ghost shadows/reflection mismatch, no seams or marked softness.
- Run a traversal shore → forest → river → clearing → ridge and back, including quick turns, walking and sprinting, collisions, reloads and day/night. Check both first and third-person. Ensure flashlight originates at lens, targets look point within reasonable arm reach; feet grounded; torch flame bends with movement and smoke detaches; grass bends and recovers after contact; body physically pushes water and changes gait; standing still doesn't continuously inject waves; reflected light responds. Confirm obstacle blocking, patch edge/recenter behavior, fixed-time solver stable through hitches.
- Stage small water/grass island clearing at neutral lighting first, then wet/night. Profile shadow map, volumetric fog, water, grass, and impostor separately. Compare CPU and GPU fallback. Start one shadow-casting handheld light; use short view-distance shadow range appropriate to flashlight. Track device lost, shader compile errors, allocation failures or visible defects; prioritize stability. Do not mark experiment successful without compiled runtime proof.
- Aim within repository budget: terrain/rocks 2 ms; vegetation 4; lighting/shadows 3; water 1.5; sky/fog 1.5; characters 1.5; post 1; reserve 2.17 (targets only). A 60 FPS frame is 16.67 ms. The existing notebook requests 30-minute release traversal and memory/streaming stability test. Maintain changelog and revertible checkpoints.

### Final agent handoff
Inspect all applicable downloaded models/textures, compare with existing assets, preserve assets and visual identity, run each small technical experiment with screenshots/captures and measurements, and explain what is improved versus merely researched. Implement only verified useful techniques. For the original videos, use time anchors and the linked complete source recordings rather than blindly extrapolating from summaries. Do not reproduce proprietary code, buy paid add-ons, copy references as textures, or silently switch engine. The objective is a native, responsive, beautiful and physically coherent exploration experience.
