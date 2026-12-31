# Engineering notebook

Target the Lenovo Snapdragon X Plus X1P-42-100, Adreno X1-45 and 16 GB shared memory at 1920 × 1200 native, 60 FPS. Test on this machine from the first build. Use Rust with Bevy 0.17 and wgpu on Vulkan for the experiment. Rust has a [Tier 1 Windows ARM64 target](https://doc.rust-lang.org/nightly/rustc/platform-support/windows-msvc.html). Verify every plugin and binary dependency separately. DX12 triggered an indirect draw assertion and then device loss in early tests. Keep it opt-in for diagnosis. Vulkan rendered the forest but debug validation flagged SPIR-V atomic memory semantics. Investigate with a newer wgpu before release. Consider standalone wgpu only if measured engine costs justify owning the renderer.

## Proposed GPU budget

| Pass | ms |
| --- | ---: |
| Terrain and rocks | 2.00 |
| Trees and vegetation | 4.00 |
| Lighting and shadows | 3.00 |
| Water | 1.50 |
| Sky, clouds and fog | 1.50 |
| Characters and buildings | 1.50 |
| Post-processing | 1.00 |
| Reserve | 2.17 |

These are allocation goals. CPU simulation and submission must also keep pace with 16.67 ms frames. Measure real passes before assigning work to compute shaders.

## Forest experiment

Try a vista containing 100,000 apparent trees. Test the following bands with transition overlap and hysteresis. Check both a moving camera and a still ridge view.

| Metres | Representation to test |
| --- | --- |
| 0–20 | Bark, branches, needles, moss, interactions, collision and chopping |
| 20–80 | Simplified animated trees |
| 80–250 | Instanced low-poly trees |
| 250–1000 | Multi-angle impostors |
| 1000+ | Canopy integrated with terrain |

Bake erosion, strata, river flow, forest placement and static ambient light offline. Keep felled-tree changes separate from the seed. Stream chunks asynchronously. Compress textures, limit overlapping cutout foliage, reuse geometry and avoid copies between CPU and GPU. Compare chunk culling with GPU visibility filtering. Prioritize sunlight, moonlight, short shadow cascades, low-resolution fog, wetness and colour transitions. Start with a flat water surface and animated normals. Add reflection cost only where the player sees it.

## Measurement contract

Run a release build plugged in, record driver and power mode, confirm physical window dimensions and backend. Walk shore → forest → river → clearing → ridge and return. Repeat with a cabin, wildlife, rain and dusk as they become available. Run for 30 minutes, compare cold and warm traversals and collect frame-time percentiles, memory growth and streaming stalls. For performance claims require native resolution with no upscaling. A debug smoke test only checks startup and rendering.

The HUD samples once per second. Logs in logs/ include startup settings, an initial mesh inventory, entity IDs, sampled view visibility, position, direction, frame rate, estimated indexed triangles, loaded mesh and standard material counts, and audio sinks. The mesh list intersects visibility flags with the main camera visibility set from the last completed frame. It cannot establish pixel coverage or actual draw calls. Windows CPU is normalized across cores. RAM is process working set. GPU sums process engine utilization capped at 100%, which can count concurrent engines together. Missing counters display n/a.

Next instrumentation should count actual submissions per pass, time each GPU pass, record individual streaming, LOD and audio events with positions and gains, and add frame-time histograms and log rotation. Keep raw captures local.
