# After Crossing

Ground textures now use mipmaps to reduce shimmer at a distance. Streamed tiles carry the same dry grass variation as the blades. From 30 to 58 metres the shader blends towards that grass colour as the blades disappear. No added grass meshes.

On the Snapdragon X Plus with Adreno X1-45 at 1280 × 800, the ARM64 hillside view settled at 60 FPS. The scripted 145 metre out-and-back run sampled 43 to 60 FPS after the first loading sample (5 FPS). This route moves faster than walking. Neither run logged shader errors.

Distant hills still look smooth and close slopes show bare ground between tufts. Check both again before release.

## Hillside grass

Streamed meadows now place one candidate tuft per jittered cell and spread four blades around each root. Each 28.8 m tile tries 5,329 tufts, down from 5,350. Returning to a tile regenerates the same blade positions. Tree placement still uses its original seed.

The final grass fade runs from 38 to 65 m, with ground colour blending from 32 to 62 m. The earlier 30 to 58 m blend above describes the first pass. A 72 m trial reached 40 to 60 FPS on the same route. At 65 m the round trip returned to 43 to 60 FPS after loading, with peak sampled RAM of 2,837 MiB versus 2,849 MiB before the change. The wooded slope still settles at 35 to 36 FPS with either range. One-second samples cannot measure individual frame spikes.

Reproduce with the ARM64 portable firstone build at 1280 x 800 and seed 710239. Run --smoke --roam for traversal and --smoke --slope for the wooded overlook.
