# After Crossing

Ground textures now use mipmaps to reduce shimmer at a distance. Streamed tiles carry the same dry grass variation as the blades. From 30 to 58 metres the shader blends towards that grass colour as the blades disappear. No added grass meshes.

On the Snapdragon X Plus with Adreno X1-45 at 1280 × 800, the ARM64 hillside view settled at 60 FPS. The scripted 145 metre out-and-back run sampled 43 to 60 FPS after the first loading sample (5 FPS). This route moves faster than walking. Neither run logged shader errors.

Distant hills still look smooth and close slopes show bare ground between tufts. Check both again before release.
