# Forest rendering notebook

## What the player sees

Use the same camera, resolution and daylight for each comparison. The slope view is an approximate recreation of the supplied screenshot. The bend tests reflected silhouettes and the wild view tests generated terrain beyond the starting area. Use a moving run to check changes at tile boundaries. A static FPS number cannot tell us if grass shimmers or trees pop.

## Video study

The eight MP4s, descriptions and available subtitles are local under target/study. The review used spaced frames throughout each clip, selected caption passages and direct audio and frame checks on grass at 02:17 and 05:40 and the Opus example at 02:22. This was a sampled review. The original footage stays out of the repo.

- [Grass](https://www.youtube.com/watch?v=bp7REZBV4P4&t=136s). At 02:16 blade shape depends on tilt and bend. Around 03:13 curved normals change the way a flat strip catches light. At 05:23–05:54 distance, density and shared wind become important. Our near strips evaluate cubic height and lean, turn normals across the blade and blend toward up at distance. The shader compensates for edge-on width and pushes tips away from the player. We still generate geometry on the CPU. Dense patch self-shadowing remains approximate.
- [Opus forest](https://www.youtube.com/watch?v=lcpTj2jWbK8&t=142s). The tiny-triangle discussion explains why preserving all leaf geometry at distance is expensive. Keep the debug views and controlled quality comparisons. Our current substitute uses real indexed meshes near the player and two crossed atlas views farther away. The Metal voxel renderer and interactive world editor remain separate research.
- [Custom engine showcase](https://www.youtube.com/watch?v=uR5EvBWxN14). The description identifies continuous geometry detail, distant voxels, screen and voxel lighting and far proxies. At about 00:41 the camera passes from an exposed field into dark canopy. By 01:43 ridges are still readable through haze. Compare canopy lighting with the open hillside before increasing bloom.
- [Mountain forest](https://www.youtube.com/watch?v=VxMwggFQRQM). At about 05:07 the river flows around dark banks. Compare water edges with slope, cover and gravel at walking height.
- [Mountain forest follow-up](https://www.youtube.com/watch?v=ACjlgxRp69c) and [author notes](https://blog.runevision.com/2026/07/supercharging-my-procedural-mountain.html). Useful chapters are impostors at 07:11, erosion at 09:53, range at 11:56 and atmosphere at 15:06. Current tree substitution is per 28.8 m tile at a 60 m centre distance. It can switch abruptly.
- [Optimisation pitfalls](https://www.youtube.com/watch?v=hf27qsQPRLQ&t=626s). Primitive setup and pixel coverage can change independently. Log visible triangles alongside timing. The HUD estimates geometry in the main view and excludes other passes.
- [Doing less work](https://www.youtube.com/watch?v=CHYxjpYep_M&t=181s). Compare occlusion at 03:01 and depth at 08:20. Current culling uses bounds and distance. A future occlusion test should conservatively preserve thin vegetation.
- [Cloud rendering](https://www.youtube.com/watch?v=Qj_tK_mdRcA). The later noise and lighting examples separate density from illumination. The current sky uses drifting layered noise and a sun direction shared with water. Volumetric clouds are still unimplemented.

## Terrain and audio

- [Point cloud sound](https://blog.runevision.com/2026/06/point-cloud-sound-for-irregular-shaped.html). Weight the direction of channel segments by attenuation and segment length. This avoids switching abruptly between two banks. We use a single spatial emitter for the resulting direction. Full stereo spread remains an open improvement.
- [Natural paths](https://blog.runevision.com/2016/03/note-on-creating-natural-paths-in.html). Penalise steep grades nonlinearly to favour traverses. A later route generator needs shared entry points between tiles.
- [Phacelle](https://blog.runevision.com/2026/01/phacelle-cheap-directional-noise.html) and [erosion](https://blog.runevision.com/2026/03/fast-and-gorgeous-erosion-filter.html). Align ridges with a slope field, refine branching detail at smaller scales and fade near peaks. Test shared edges before changing the seed landscape. Neither filter is in this release.
- [Atmospheric perspective](https://blog.runevision.com/2025/06/notes-on-atmospheric-perspective-and.html). Distance should compress contrast toward the horizon colour. Check layers against the sky in each daylight preset. Avoid a uniform white overlay.

## Building with Firstone

Run python tools/firstone.py P:/Unity-Projects/firstone with NumPy and Pillow. The importer reads the local Unity 6000.7 cache layout for Pine A, B and D LOD2. It also prepares the baked billboard, bark and terrain maps. It writes private build inputs under src/firstone. Build with --features portable,firstone. Use only with the corresponding licensed demo. The default source build uses procedural pines and fallback ground maps. Never commit the Unity cache or standalone art files.

## 0.4.0 field notes

### Camera and character tests

This release uses first person. Two prototype models were rejected for mismatched proportions and gait. The next third-person test needs a realistically proportioned adult in everyday clothing, matched locomotion clips and clearance checks against trees, banks and boulders.

### Shadows and distance

The original 36 m cutoff and trunk-only outer shadows produced long lines with abrupt ends. [Microsoft's cascade explanation](https://learn.microsoft.com/en-us/windows/win32/dxtecharts/cascaded-shadow-maps) describes blending adjacent regions. Bevy 0.17.3 stops at the last one. The app adjusts the loaded directional shadow function to fade from 35.6 to 54 m. Check the startup log for "Directional shadow fade installed" on engine upgrades. The two cascades overlap by 22%. Crown shadows sample one in nine actual foliage triangles. This approximation misses some branch detail.

Early tests on the Adreno X1-45 slope at 1280 × 800 saw 17–18 FPS with three cascades to 96 m and full crown masks. Two cascades with sampled crowns reached about 29 FPS at 78 m and 32 FPS at 64 m. These were development runs with several variables changing. Treat them as observations, not isolated GPU timings.

The [grass distance technique](https://developer.nvidia.com/gpugems/gpugems2/part-i-geometric-complexity/chapter-1-toward-photorealism-virtual-botany) inspired distance-based suppression of motion and blade contrast. Wind now falls away between 4 and 12 m. Pine maps get alpha-weighted mip levels. The 55–67 m dither transition produced visible checkerboards. Detailed trees now switch to atlas cards at 69 m. This can still pop.

### Voxel test

Run `python tools/voxel_probe.py` after importing Firstone. This CPU experiment samples alpha-masked triangles into surface voxels and renders 64 orthographic views per variant. At 64 cells high, A, B and D used 1,218, 741 and 2,048 occupied cells. At 128 they used 4,828, 2,786 and 7,970. These samples test the silhouette and storage cost. They do not benchmark a GPU voxel renderer. The game still draws four triangles per distant pine.

### River edge and distant cover

The ten meadow cells on each axis now span the full 57.6 m home square. The old 50 m planting area left 3.8 m on each side before streamed ground cover began. A continuous density ramp replaces the step at 12 m. Elevation and two scales of noise drive grass colour across the meadow, streamed blades and ground cover.

On streamed tiles, low clumps share one mesh per tile. They rise into view between 10 and 26 m, overlap the detailed blades as those fade at 38–65 m, then sink between 69 and 103 m. Turf colour variation remains on the terrain. The first five-leaf version looked like giant folded paper near the camera. The revised version uses five tapered triangles per clump instead of fifteen.

Rebuild the private atlas with `python tools/firstone.py P:/Unity-Projects/firstone` before compiling with Firstone. The two perpendicular views for each of A, B and D share one texture. The earlier atlas always showed pine A. Detailed meshes are unchanged. Check the 69 m switch in motion, since a still frame cannot establish temporal stability.

At 1280 × 800 on the ARM64 Adreno X1-45 build, the slope settled at 33–34 FPS compared with 35–36 before adding the extra layer. The streamed river reached 60 FPS and the moving route ranged from 37 to 60 after startup before the last four home tiles received clumps. The far slope still reads too smooth in places. Four release tests passed including repeatable tussock positions.

### Firstone terrain, rocks and wind

Run `python tools/firstone_landscape.py P:/Unity-Projects/firstone` alongside the pine bake before building with Firstone. This reads the project without changing it. The local inputs in `src/firstone` remain outside git. The new bake requires UnityPy, scipy, numpy, Pillow, ufbx and trimesh.

Terrain 1,1 contains 2049 × 2049 samples across 1 km. The bake subtracts the broad grade from the lightly filtered surface and keeps every fourth sample. The game mirrors that relief across tile edges and blends it over 3 to 22 m from the bank. The seeded river and broader hills still determine the layout. No Unity noise generator was assumed. The three textured rock meshes use 856, 1100 and 838 triangles. Pine A, B and D retain their existing SpeedTree LOD2 geometry.

The shader previously measured tree height above sea level. Each pine now carries its own gust phase, local slope, squared height above its root and branch flexibility. The base stays planted. Distant cards stay still. The weather uniform approximates a moving pressure gradient and solar heating around the player. Daytime flow tends uphill and reverses after dark. Terrain exposure is sampled once per tree during generation. Grass uses the same passing gusts with faster local ripples. This is an artistic model without physical temperature or pressure units.

### Daylight and reflection pass

Clouds drift in world space. Two broad noise layers from the sky darken vegetation and streamed soil with an approximate fixed midday projection. This does not shadow every material or track the changing sun angle. Bark uses higher roughness and lower reflectance. The mirror pass clips submerged streamed soil, water samples a smaller distortion offset and the riverbed contributes less through the surface. Recheck the original bend while moving.

Use `--smoke --hiker --lineup` to inspect all three local Rocketbox conversions. Add `--stride` for the walk cycle. Normal play uses one visible model with idle, walk and run clips. Deep swimming still needs its own animation.
The bank pass uses a jittered 34 by 34 grid per nearby 8 m cell. Every sample between -0.045 and 0.48 m receives reeds. Streamed blades increase to nine per clump at the waterline. At 1280 by 800 the reach test ranged from 44 to 57 FPS after startup. A green reflection patch is still visible at the bend.

### Flashlight and movement

F toggles a warm 34 m spotlight in either view. It follows the camera aim from shoulder height in third person. The spotlight has a shadow pass while lit. Run `--smoke --sunset --test-lamp` to compare the prompt and lit scene. The test switches the light on after eight seconds.

The grass shader bends a narrow strip behind the player along their travel direction. Four recent alternating foot contacts drive short, drifting wave slopes in shallow water. The contacts follow distance travelled rather than skeletal foot timing. See [interactive grass](https://penev.tech/labs/grass) and [water surface normals](https://developer.nvidia.com/gpugems/gpugems/part-i-natural-effects/chapter-1-effective-water-simulation-physical-models).

Run `python tools/firstone_ferns.py P:/Unity-Projects/firstone` before building with Firstone. This reads the three Fern meshes and the fourth TIFF channel for opacity. Firstone also contains Heather A/B, grass and dry grass A–D, shrubs and twig bushes under Prefabs/Details. Those remain candidates for future biome work.

### Handheld light, night rendering and valley shape

V switches views, C cycles hikers and F toggles the light. Esc opens the pause menu with Settings and Controls. The three first-person arms come from the existing Rocketbox body meshes. Run `python tools/grip.py` with NumPy, SciPy, Pillow and trimesh installed to bake the finger poses. Third person overrides wrist and finger rotations after animation evaluation. The light and barrel share a palm-space anchor. The original [Tevy tactical flashlight](https://tevy.dev/models/tactical-flashlight) is CC0. The local version uses decoded geometry and simplified metal and glass materials.

Water samples the spotlight shadow map and uses a 32 by 32 local riverbed depth grid and the viewing angle to attenuate transmission. This assumes one local spotlight. Leaf shadows use the existing sampled crown meshes. There is no indirect light bounce or full underwater camera model. The secondary valleys narrow uphill and join alternating banks. This remains a fixed water plane, with no erosion or simulated discharge.

At night the renderer skips directional shadow maps, mirror updates and streamed tiles entirely beyond 48 metres. The light reaches 34 metres. The map retains loaded state. This saves rendering work without reducing texture resolution. Test with `--smoke --night --test-lamp` and compare against `--smoke --hiker --test-lamp`.

[Red Blob Games on terrain and tree spacing](https://www.redblobgames.com/maps/terrain-from-noise/) informed the separate moisture and stand fields. Streamed stands use minimum spacing within each tile, slope rejection and a wetter exclusion zone. The river corridor varies in width and the old straight ramp is replaced by warped multi-scale relief. [Génevaux et al. on hydrology](https://perso.liris.cnrs.fr/egalin/Articles/2013-river-networks.pdf) describe building terrain around a drainage network. The main channel and its side branches share a fixed water level. A downhill tributary network would need a varying water surface and a new flow field.
