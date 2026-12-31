# Forest study and controls

Esc pauses movement, releases the cursor and mutes the river. Choose Settings and click a row to cycle its value. Esc backs out one screen. Hold left Alt while playing to reveal a clickable Pause button. F1 cycles FPS, full diagnostics and hidden. F4 switches window size. Live settings save to settings-v1.txt in the working directory (LocalAppData/Nesos in portable builds). Smoke tests ignore this file.

## What informed this pass

- Firstone, TerrainDemoScene_URP. TerrainGrass.shadergraph exposes terrain colour matching, distance fade bias, normal strength and subsurface colour. Its Wind subgraph combines position variation, wavelength, turbulence, ripples and gust controls. Grass_Moss_A tiles every 2 terrain units, Heather_A every 10 and Pebbles_B every 20. A single repeated ground texture cannot reproduce those scales. [Previous project inspection](upper-reach.md).
- [Wohllaib, GDC](https://www.youtube.com/watch?v=Ibe1JBF5i5Y) and [GodotGrass](https://github.com/2Retr0/GodotGrass). The meadow now stores blade edge in the sign of its length. The vertex shader uses that sign and the horizontal normal to widen edge-on ribbons while keeping tips tapered. This adds no geometry. [Unity-Grass](https://cainrademan.github.io/Unity-Grass/) uses compute culling. Our current path keeps Bevy tile culling and switches the original meadow from six triangles per blade plus seeds to one triangle without seeds at 15 m. The cutoff is 46 m. The change is per tile and can pop.
- [Sanders, GDC](https://www.youtube.com/watch?v=wavnKZNSYqU). A wind field with fine detail near the player offers a shared source for trunks, grass and debris. We still use procedural vertex wind. Video review used captions and sampled slides.
- [Patry, SIGGRAPH](https://advances.realtimerendering.com/s2021/jpatry_advances2021.pdf) treats sky and haze as linked lighting. Compare the [Bevy atmosphere example](https://bevy.org/examples/3d-rendering/atmosphere/) with our procedural sky before replacing it. The [cloud crate](https://docs.rs/bevy-volumetric-clouds) documents a fixed 1080p target, an awkward fit for 800p. Bevy 0.17.3 VolumetricFog exposes sample count. Low uses 5 steps and High uses 9.
- [Forest demo](https://discourse.threejs.org/t/a-forest-of-octahedral-impostors/85735) switches from simplified geometry to impostors at 100 m. Study [Brucks](https://shaderbits.com/blog/octahedral-impostors) and [bevy_flora](https://docs.rs/bevy_flora) before adding a tree atlas. Our expensive view includes overlapping nearby crowns, which distant impostors alone cannot fix.

## Reproduction

Use --smoke --slope at 1280 x 800. The position is from the player screenshot. The heading is approximate and includes 185 trunks in the view cone. Add --profile to isolate features. During the first run the steady view held 31 FPS. One fog step gave about 33, shadows off 45, original meadow grass hidden 37 and home crowns hidden 38. The grass and crown groups exclude the newer streamed cover. These isolated changes overlap, so their gains cannot be added.

Use --smoke --menu to open pause, visit Settings, turn light shafts off then low, return and resume. The script exercises the action handlers and leaves saved options alone.

## Standard shadows

The original Gaussian filter remains available as Soft. Standard uses hardware 2 × 2 filtering. At the same position and orientation the new default and grass detail levels produced 42 FPS median over the last 13 one-second readings, up from 31 before. The estimate of visible geometry dropped from 2.02 M to 0.87 M triangles. The shadow edges are sharper and the far riverbank loses fine seed heads. This is a stationary comparison, not sustained gameplay.

[Before](slope-before.png) · [After](slope-after.png) · [Pause](pause.png) · [Settings](settings.png)

The original river measured a median 58 FPS over the same 13 readings, ranging from 42 to 60. [River capture](river-settings.png)
