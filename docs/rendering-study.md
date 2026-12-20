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
