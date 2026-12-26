# Upper Reach study

Use F5 to visit the bend at z = 74 m. F3 returns to the original river. F4 switches resolution. Start at 1280 × 800 for the visual study. The longer-term target remains 1920 × 1200 at 60 FPS.

## Firstone reference

I inspected the serialized PC settings and TerrainDemoScene_URP files in the local Unity project. These describe the saved scene. Runtime overrides and the cost of individual passes were not measured. No Unity files were copied into the game.

- ProjectSettings/QualitySettings.asset selects PC and points to URP-LowQuality Pipeline Asset. Despite the filename it sets full render scale, HDR, one sample per pixel, main light shadows at 2048, four cascades and a 1000 m shadow distance. It supports soft shadows and disables additional light shadows. Keep our two cascades over 36 m until a capture proves longer shadows justify the cost.
- Scenes/TerrainDemoScene.unity enables post processing and references the global PostProcess Profile. Fog is pale blue, exponential, density 0.0005. The Sky material has exposure 0.0035 and neutral tint. Exposure and fog values depend on the scene scale and source sky.
- Prefabs/Volumes/PostProcess Profile uses ACES (mode 2), saturation +20, contrast 0, post exposure 0. Shadow and highlight offsets are about -0.025 and +0.037. Lift and gain offsets are -0.012 and +0.091. Bloom threshold is 2, intensity 0.53 and scatter 0.405, with a warm tint. Vignette intensity is 0.261, smoothness 0.632, chromatic aberration 0.027. Nēsos uses ACES fitted, modest saturation, cooler sunlight and lower bloom. The two engines use different scales.
- WaterDepthBased.shadergraph samples scene depth and scene color. It includes time, normal strength and Fresnel nodes. The material pairs cyan shallows with slate depths, rim motion (0.03, 0.044), tiling 18 and Fresnel exponent 3. This is evidence of a surface shader. It does not establish fluid simulation. Our existing planar reflection remains in use.
- Terrain overrides include detail density 0.75 and distance 155. The ten terrain layers include grass, grass soil, heather, moss, mossy cliff, black sand, pebbles and tidal pools. TerrainGrass includes terrain color matching, subsurface color, wind yaw, wavelength, turbulence, blasts and ripples. Matching ground color to plants is the next useful shader experiment.

## What changes when walking

The 7 × 7 terrain grid now has a separate moving 5 × 5 grid of 8 m detail cells. One new cell enters per frame, nearest first. The fixed seed and integer cell address regenerate the same detail on return. Cells leaving the grid release their entities. Existing grass remains visible farther away.

Water-relative elevation selects reeds. Noise controls patch density, dry tips and clusters of flowers. The wind shader bends grass away from the camera and moves petals with the stem. Outside the meadow, rocks cluster in decreasing sizes, with ferns on higher ground and cobbles along the channel. These props are visual only. Abrupt transitions at the detail radius, sparse distant cover and straight-edged terrain remain visible.

## Next checks

1. Walk from the meadow to the bend, watch the cell boundary, and measure frame-time spikes during generation.
2. Blend gravel, moss and soil from shared slope and moisture fields. Use the same fields for ground color and plants. Add canopy shade and fallen wood.
3. Share a wind field between foliage and water. Add wakes and persistent grass recovery, then collision and breakable props.
4. Compare the same route at native resolution after the compact view holds its budget.

## Release check on Snapdragon X Plus

Windows ARM64 Vulkan at 1280 × 800. Each run logged 21 one-second HUD readings. The last 13 readings gave the following results.

- Original river before changes, median 48 FPS (48–49).
- Same river after changes, median 49 FPS (46–50).
- F5 bend, median 60 FPS (60–60).
- Automated route from x = -7 to -152 and back, median 57 FPS (40–60). The first eight seconds include part of the outbound journey and are excluded here too.

These are short samples. They cannot resolve individual frame hitches or sustained thermal performance. The one FPS difference at home is too small to establish a speedup.

[Before](baseline-800.png) · [After](river-800.png) · [Outer river](upper-reach.png)
