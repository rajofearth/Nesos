# Sea Remembers | art bible

## Aim

Painterly realism: observed Adriatic light, believable scale and surfaces, with selective simplification in shape and detail. The world should feel painted by light, not covered in a painted filter. Keep the current concept framing as a target, not as proof that its geometry or details exist in the build.

The emotional read is specific: Mira is the warm human mark on a pale working ferry; the same stair, arch and pine connect the bright cove to the drowned street. Keep the fiction on a quiet south Adriatic island in early summer, circa 2006. Do not let postcard blue, orange props or ruin dressing replace the story.

## Palette

These are starting swatches for albedo, not final displayed RGB values. Lighting and tone mapping will shift them. Sample real reference photos in the same light before locking production textures.

| Use | Starting color | Direction |
| --- | --- | --- |
| Sunlit limewash | `#D9C9A8` | warm chalk, not white |
| Shade on limewash | `#8F8B7B` | cool gray olive, retain detail |
| Local limestone | `#A99575` | honey-gray with sparse pale faces |
| Dry path dust | `#9C8663` | muted ochre, broken by stone |
| Deep pine | `#263B32` | nearly black green in shadow |
| Olive leaf | `#68704A` | dusty, varied green |
| Tile | `#984F3C` | old red clay, low saturation |
| Shutter | `#344A3E` | dark weathered green |
| Sheltered shallows | `#508F83` | green-blue, visible bed |
| Cove depth | `#31596A` | blue slate, fades with depth |
| Mira shirt | `#C47754` | sun-faded apricot; sole strong warm cloth accent |
| Lantern | `#E8A64F` | small warm source, controlled spill |

Balance target in a normal daylight shot: limestone and plaster own the broad values; foliage gives dark anchors; sea is a middle value; Mira’s shirt gets the clearest warm chroma. Avoid cyan water, pure white walls, black foliage and uniformly orange stone. Night holds blue-gray ambient shapes while warm windows and lanterns mark inhabited places. Keep enough value separation to read stairs with sound off.

## Shape and surface rules

- Build from large readable masses first: sheltered bay, pine canopy, clustered roofs, stair, arch and quay. Break silhouettes with irregular but plausible coast and roof lines; no evenly spaced assets.
- Real proportions and wear, simplified at distance. Put sharp geometry and texture contrast at hand height, stair edges, repaired lintels, shutters and objects Mira touches.
- Use broad low-frequency color variation, then a few small marks. Painterly means grouped values and deliberate edges, not brush-stroke noise on every pixel.
- Make the dry and drowned places share exact landmarks and coordinates. Underwater wear follows exposure: algae in joints and shaded pockets, salt and tide marks near the waterline, cleaner sheltered stone. Keep a few cared-for signs below water: mended shutters, a dry lamp shelf, a chair at a table.
- Never apply one global “ruin” pass. No uniform green tint, repeated crack decal, floating debris everywhere or random distress without a cause.

## Material recipes

Keep authoring parameters simple enough to implement in the current Bevy renderer. Start with `StandardMaterial` for authored meshes and the existing custom WGSL route only where it fixes a visible limitation. Prefer a few shared materials plus vertex color variation over a large unique texture set.

| Material | Recipe | Placement and failure check |
| --- | --- | --- |
| Lime plaster over stone | Warm off-white base; roughness `0.82–0.95`, metallic `0`. Use broad mottling at low contrast, sparse hairline cracks, darker dampness only near ground and joints. Geometry carries corners and deep chips. | Wall bays and courtyard. If it reads like marble, stucco noise is too contrasty or too fine. |
| Limestone blocks | Gray-honey base; roughness `0.78–0.96`; block size follows real module, with shallow bevels and a restrained normal map. Break the pattern with occasional larger repaired blocks. | Retaining walls, steps, arch. Show wear on exposed treads and corners, not every face. |
| Clay tile | Muted red-brown; roughness `0.7–0.9`; variation by tile rows, dark gaps under overlaps. Use a few silhouette chips; no metallic shine. | Roofs. At gameplay distance, roof planes should read as grouped bands, not a red checkerboard. |
| Pine and olive | Bark in gray-brown plates; leaves vary between dusty olive and deep green. Use layered cards/clusters with uneven density and a lit edge, preserve canopy silhouette. | Pine frames the cove; olive and vine groups mark gardens. Avoid repeated identical spheres and neon green. |
| Ferry paint and wood | Off-white aged paint with restrained grime at seams; dark blue hull band; rail metal roughness `0.35–0.6`; bench wood roughness `0.65–0.85`, warm but not glossy. Add bolts, rub marks and rope as geometry where close. | Keep openings and gate legible. No rust blanket; inspect `rust-audit.md` before adding corrosion. |
| Shallow water | Existing custom water shader can support authored color and wave response. Begin with a calm surface, green-blue shallow tint, bed visibility, broad soft reflection and foam only at shore/contact. Make depth change the color gradually. | The current build shows a broad flat shelf and mottled bed with little convincing depth. First test one bounded cove and shoreline mask; do not add a town under water until ocean exclusion works. |
| Submerged stone | Same limestone family with reduced contrast and saturation, cooler ambient, slight distance fade; localized algae at creases. Preserve chipped tread silhouette. | Keep the first three steps readable from shore. Don’t use a uniform teal overlay or murky fog to hide geometry. |
| Night windows and lantern | Warm emissive pixels/planes kept small; real local light only at hero fixtures. Let cool ambient retain roof and stair information. | Lantern leads the eye without bleaching Mira or turning every window into a beacon. |

Start with color, roughness and geometry. Add normal/roughness maps where the existing texture path can use them; check `src/rendering.rs`. Do not depend on tessellation, layered procedural material graphs, screen-space refraction, volumetric caustics or artist-facing node tools in the runtime unless implemented and measured. The high-end Naughty Dog material workflow is a reference for layered specificity and generator reuse, not an assumption about our toolchain.

## Lighting

Use one dominant sun direction per time of day and let architecture explain the shadows. The studio lesson from Naughty Dog is useful here: constraints around natural light made the team design for sun direction and window placement. Keep this project’s own warm coastal palette and less dramatic contrast.

- **Day:** slightly warm direct sun, cool sky fill, soft but directional shadows. Keep skin and plaster below clipping. Favor a side or three-quarter sun across the quay so treads, face planes and rail read.
- **Late afternoon:** lower sun and longer shadows, warm stone edges, sea stays green-blue. Let the apricot shirt remain distinct without increasing saturation globally.
- **Night reveal:** moon/cool sky fill carries forms; lantern, windows and one distant beacon provide motivated warm accents. Reveal the lower town at the crest, not through a bright horizon gradient.
- **Underwater:** attenuate contrast and warm wavelengths with depth, but preserve a local readable route. Use surface direction and a few caustic accents only if the build can render them cheaply; never paint moving caustic noise over the whole view.
- **Production check:** compare the same camera and exposure at day, dusk and night. No auto exposure jump may erase the reveal or flatten the face.

## Read and critique rubric

Score each item 0–2: `0` fails, `1` partly reads, `2` reads immediately. Review at gameplay camera size, not only as a close render.

1. **Story read:** Can a new viewer identify Mira, her pointing direction and the beacon without a caption?
2. **Landmark continuity:** Can they match the stair, arch and pine across dry and submerged views?
3. **Composition:** Does the camera preserve the concept’s useful framing while fixing the gangway landing and keeping the walkway clear?
4. **Material truth:** Do plaster, limestone, tile, painted metal, wood and water differ in value, roughness and edge wear?
5. **Light:** Is there a clear source and direction? Does the face stay readable without a fake glamour key?
6. **Painterly control:** Are broad shapes calm and edges selective, with texture detail concentrated where it helps recognition?
7. **Place:** Does it suggest a lived-in south Adriatic cove without generic Greek-island shorthand or unsupported historical claims?
8. **Runtime:** Does the result work in the actual Bevy build at target quality, without relying on a still-image trick?

Any zero means revise before adding detail. Any score improvement should be tied to the camera, build and change recorded in the image caption or commit note. Ask one person outside the art task to name what they see and where they would go next; don’t explain the image first.

## What the current images prove

`early-study.png` is an ImageGen concept sheet, not a game capture. Its useful result is four views with repeated cove landmarks and a strong character accent. It also invents details: Mira has a bright hair clip instead of the story hair tie; the photo does not clearly establish both children; the lower left has steep rocky steps while `recovery-coast.png` shows a shallow shelf; the ferry ramp is broad and vehicle-like, and its contact/landing is not a verified playable transfer. Treat those as paint-over targets, not assets or measurements.

`recovery-coast.png` is a real build capture at `109 fps | High` in the supplied image. It proves the engine renders sky, a wide exposed shelf, visible shallow bed and water surface together. It does not prove the visual target is met: shoreline is nearly level, distant land is sparse, water/bed boundary is broad and weak, and there are no cove landmarks, structures, character, or matching dry/night states. That is the actual art gap. Fix the cove silhouette and depth transition before dressing it.

## Feasibility in this repository

The project uses Bevy `0.17.3` (see `Cargo.toml`). Existing code already has `StandardMaterial` for ordinary meshes, shared authored texture handling and presets in `src/rendering.rs`, custom WGSL materials and shadows in the Downs renderer, time-of-day lighting, fog, a custom water shader, and wind/vegetation shaders. This supports a practical first pass now: tune material base colors and roughness; use a few modest licensed tileable maps; shape modular stone/plaster pieces; light a single cove camera; author sparse vertex color variation where it is easier than another texture.

The present renderer is not an editor workflow for artists: material values and bespoke shader controls are in code, and this repo does not establish a configured Blender-to-glTF art pipeline or a tested character rig import path. The opening materials can be built from simple meshes and existing PBR/custom shader support, but a production Mira face, animation, an actual passenger ferry interior, precise water masks and playable boarding transfer are not demonstrated by this screenshot. Confirm Blender availability and test one exported mesh/material/rig before commissioning or buying content. The Unreal-only Fab kits noted in `materials-sound.md` do not become usable here by virtue of a listing; inspect conversion quality, license and engine behavior first.

## First art pass, low cost

1. Make one bounded test camera that contains a believable cove lip, three stone treads, one pine silhouette and a small patch of clear shallows. Reuse the same coordinates for day and night.
2. Block the shoreline depth transition and a simple ocean exclusion mask. Render three versions: current; cove geometry only; cove plus a restrained depth tint. Keep the best based on the rubric.
3. Add one plaster wall bay and one repaired stone stair with the recipes above. Use roughness/color before extra detail.
4. Place one stand-in for Mira at the concept scale and check shirt/background separation. Do not spend time polishing the concept’s incorrect clip or photo; correct those in a revised concept after the cove read works.
5. Save captures from the running build at a fixed resolution and quality. Compare on the same view; report measured runtime FPS separately from editor or capture FPS.

This is a proposed test sequence, not a claim that the work or performance has already been completed.

## Sources

- [Naughty Dog, 10th anniversary development reflections](https://www.naughtydog.com/blog/celebrating_the_10th_anniversary_of_the_last_of_us): art director Erick Pangilinan on natural-light constraints, window placement and visual identity; animator Eric Baldwin on restrained facial performance.
- [Jonathan Benainous, Naughty Dog, “Designing the Last of Us: 3D Materials and Shaders”](https://www.adobe.com/products/substance3d/magazine/designing-the-last-of-us-3d-materials-and-shaders.html): layered material blending, procedural variation, texture/modeler collaboration, scale and consistent texel density. Use as production principles, not as a required tool purchase.
- [Rare, “The Technical Art of Sea of Thieves,” SIGGRAPH 2018](https://history.siggraph.org/wp-content/uploads/2022/09/2018-Talks-Ang_The-Technical-Art-of-Sea-of-Thieves.pdf): primary technical breakdown of shallow/deep water color, view/sun response, authored foam and performance-oriented cloud rendering. Its stylized ocean system is not a drop-in match for this cove.
- [Rare, “Let There Be Light,” Sea of Thieves Inn-side Story](https://www.seaofthieves.com/news/archive/inn-side-story-4): official art-team discussion of the game’s lighting effects.
- Project evidence: [direction](direction.md), [benchmark](benchmark.md), [rust audit](rust-audit.md), [materials and sound](materials-sound.md), `early-study.png`, `../../../island/media/recovery-coast.png`, `Cargo.toml`, `src/rendering.rs`, `src/main.rs`, and `src/downs/`.
