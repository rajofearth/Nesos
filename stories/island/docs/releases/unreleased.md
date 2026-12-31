# After Crossing

Ground textures now use mipmaps to reduce shimmer at a distance. Streamed tiles carry the same dry grass variation as the blades. From 30 to 58 metres the shader blends towards that grass colour as the blades disappear. No added grass meshes.

On the Snapdragon X Plus with Adreno X1-45 at 1280 × 800, the ARM64 hillside view settled at 60 FPS. The scripted 145 metre out-and-back run sampled 43 to 60 FPS after the first loading sample (5 FPS). This route moves faster than walking. Neither run logged shader errors.

Distant hills still look smooth and close slopes show bare ground between tufts. Check both again before release.

## Hillside grass

Streamed meadows now place one candidate tuft per jittered cell and spread four blades around each root. Each 28.8 m tile tries 5,329 tufts, down from 5,350. Returning to a tile regenerates the same blade positions. Tree placement still uses its original seed.

The final grass fade runs from 38 to 65 m, with ground colour blending from 32 to 62 m. The earlier 30 to 58 m blend above describes the first pass. A 72 m trial reached 40 to 60 FPS on the same route. At 65 m the round trip returned to 43 to 60 FPS after loading, with peak sampled RAM of 2,837 MiB versus 2,849 MiB before the change. The wooded slope still settles at 35 to 36 FPS with either range. One-second samples cannot measure individual frame spikes.

Reproduce with the ARM64 portable firstone build at 1280 x 800 and seed 710239. Run --smoke --roam for traversal and --smoke --slope for the wooded overlook.

## Wooded Downs

The separate `downs` binary plants the floodplain in groups, with open pasture at the overlook. Trees use a shared trunk and foliage mesh close to the camera. From 16 to 21 metres a dithered transition switches to one of four baked projections. The outer stands fade from 365 to 435 metres. The same positions drive projected shade on grass and soil and a canopy height map for approximate river reflections. No second camera is needed. The sky integrates nine samples through a moving cumulus layer.

The tree bake uses [Tree Small 02](https://polyhaven.com/a/tree_small_02) from Poly Haven under [CC0](https://polyhaven.com/license). To regenerate the two runtime files, fetch the 1K glTF and matching binary from [the file manifest](https://api.polyhaven.com/files/tree_small_02). Install NumPy, SciPy and Pillow, then run `python tools/bake_copse.py path/to/tree_small_02_1k.gltf`. The approved grass and river build on main remains available at 87fd207.

Known limits include repeated silhouettes from one source tree, a visible change of viewing angle on distant trees and coarse reflections. Projected shadows and the water trace approximate foliage, so individual branches do not match. The sky and reflected clouds share a weather map but use different sampling budgets. Walking and sprinting slide along the trunks. The collision radius approximates the lower trunk and ignores overhanging branches.

The player now slides around lower trunks in 12 cm movement steps. The terrain cache reuses overlapping texels and calculates only the new rows or columns. Moving four metres along one axis updates 1,024 of 65,536 cells on the CPU. The GPU texture upload is still full size. A byte comparison against a fresh bake covers a diagonal shift, negative coordinates and a teleport.

All 20 ARM64 release tests passed. At 1280 × 800 on Adreno X1-45 Vulkan, the four stationary smoke runs averaged 42 FPS at the overlook, 54 at the river, 44 in the grove and 43 at the sunset ridge. Each mean uses samples 2–7. These are stationary results from the woodland pass before the cache update. A final grove smoke test averaged 43 FPS. See [remaining work](../downs-remaining.md).
