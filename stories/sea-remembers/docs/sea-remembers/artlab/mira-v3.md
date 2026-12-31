# Mira, third study

For an optional replay, run `python stories/sea-remembers/experiments/restore.py` from the workspace root first. It restores the mesh and two generator inputs as ignored local files. In a shallow clone, first run `git fetch origin tag experiments/mira-2026-12-30`.

> Archived character experiment. The face and body were rejected. Keep these files for comparison only.

The [ferry sketch](../early-study.png) shows Mira turning back mid-laugh. Use the [expression sheet](../../../assets/artlab/mira/mira-character-study-v1.png) for cheek lift and the [turnaround](../../../assets/artlab/mira/mira-neutral-turnaround-v1.png) for the bob, chin, nose and clip. [V2](mira-v2.png) shortened the lower face and widened the cheeks. The result looked stiff even with a smile. Check the neutral silhouette first, then test the same head in motion.

## What informed the build

* [Humanoit gaze targets](https://github.com/azakhary/humanoit/blob/c4ebe8837b0713fc2cd6ee58fae908f007265278/src/posing/gaze-target.js) use a frame tied to the face. Mira's gaze uses local eye coordinates and a delayed neck turn. The atlas limits how far the eyes can travel.
* [Nobody's head](https://github.com/EddizEge/nobody/blob/285b40c7970913da2d9d978711de83ea645ffe45/src/kafes/kafa.ts) subdivides a cage and applies fitted offsets with stable vertex order. The useful constraint here is that the lashes, cheeks and lips must follow the same deformation on every frame. The viewer always starts from the resting positions to avoid drift.
* [Epic's cheek raise](https://dev.epicgames.com/documentation/metahuman/mh-standards-docs/eyeCheekRaiseL) describes how skin moves up toward the eye. Check the lower eyelid when judging a smile. Check the silhouette at the temple and under the jaw in profile.

## Rights and scope

[Humanoit's license inventory](https://github.com/azakhary/humanoit/blob/c4ebe8837b0713fc2cd6ee58fae908f007265278/LICENSES.md) separates MIT editor code and three named porcelain maps from character packages. The Momentum rig has an Apache license and notice. Publisher terms apply to other character data, and SAFE-Hair inputs have research restrictions. [Nobody](https://github.com/EddizEge/nobody/blob/285b40c7970913da2d9d978711de83ea645ffe45/LICENSE) uses MIT with [separate notices](https://github.com/EddizEge/nobody/blob/285b40c7970913da2d9d978711de83ea645ffe45/THIRD_PARTY_NOTICES.md) for some shading methods. Neither repository supplies files for this package.

[MPFB core assets](https://static.makehumancommunity.org/mpfb/faq/is_it_really_free.html) offer a CC0 base mesh, targets and skins. Check community add-ons individually. A fitted base is useful for joint loops. It still needs the specific head proportions, hair and clothes from the sheets.

## Rebuild the comparison checkpoint

The [face grid](mira-face-grid.jpg) and [body grid](mira-body-grid.jpg) compare the new eight-view concepts with Bevy. This checkpoint uses the [MPFB core mesh and weights](https://github.com/makehumancommunity/mpfb2/tree/33c2ef9af463d4e3c245026dfb5e27902584102c/src/mpfb/data), the six core female macro targets and a separate portrait. The vendored files retain the [asset license](../../../tools/artlab/mira/mpfb/LICENSE.ASSETS.md). The generated concept sheets extend the two original Mira studies. No Humanoit character data is included.

Use Python with NumPy, SciPy, Pillow and trimesh. Run from the `stories/sea-remembers` folder on Windows ARM64.

~~~powershell
python tools/artlab/mira/portrait.py
python tools/artlab/mira/wardrobe.py
python tools/artlab/mira/assemble.py
cargo build --release --locked --target aarch64-pc-windows-msvc --bin artlab
python tools/artlab/mira/orbit.py
python tools/artlab/mira/compare.py
python tools/artlab/mira/capture.py
~~~

F switches between head and full figure in the courtyard. Space opens the smile. The eye movement follows the atlas, and the head turns around a separate pivot. The skin has 32 joints. The viewer does not play a walk cycle. The profile shows a shallow mouth, a narrow neck, stiff hair ends and collar intersection. The hands rest closer to the shorts than the concept pose. Use the grids as the baseline for the Humanoit fit.

## Humanoit fitting

The [editor recipe](../../../tools/artlab/mira/humanoit.mjs) uses the local Petite runtime from [Humanoit](https://github.com/azakhary/humanoit/tree/c4ebe8837b0713fc2cd6ee58fae908f007265278). Follow the [local setup](https://github.com/azakhary/humanoit/blob/c4ebe8837b0713fc2cd6ee58fae908f007265278/docs/local-setup.md) in target/ref-humanoit, with the publisher files outside Git. Start the development editor from that checkout. Keep it on the loopback address.

~~~powershell
$env:HUMANOIT_HOME = "$HOME/Humanoit"
npm run dev:petite -- --port 5848
~~~

From the Nēsos root, use Node and Edge to fit a fresh project or reopen one for the turntable. The fit command refuses to replace an existing project. The next command refreshes the review PNGs in the named project's views directory.

~~~powershell
node tools/artlab/mira/humanoit.mjs Tide --fit
node tools/artlab/mira/humanoit.mjs Tide --plain
$views = "$HOME/Humanoit/Mira/Tide-plain-views"
python tools/artlab/mira/compare.py $views $views HUMANOIT
~~~

The fitted project lives in ~/Humanoit/Mira. The editor uses the built-in hair design commands to generate a bob from a part, tip heights, curl settings and front silhouette measurements. The face stays editable through the native head controls. The camera rotates in 45 degree increments around a fixed target for each crop. The grid lines help compare landmarks. The concept views are illustrations, so a small difference between views may come from the drawing itself.

The first fitted bob covered the brows and the first shirt clipped the shorts at both hips. The Harbour pass opens the fringe, softens the jaw, widens the hair around the cheeks, replaces the fitted top with a loose tour tee and adds canvas shoes. The tee has a built-in print. The original concept has a plain tee.

The Cove pass increases head scale from 1.105 to 1.218 and extends the curls at the nape. Use `--fit --orbit --plain` to save and reopen in one run. The `--plain` flag disables the ink layer in the local review shader only. Opening the project normally still shows the graphic. Check the material again when importing into Bevy.

Keep private character files, Humanoit projects and covered exports outside the repository. The viewer in artlab-mira-v3 uses the earlier MakeHuman checkpoint.

## Pearl in Bevy (historical recipe at d8ed9b9)

Pearl raises and narrows the jaw angle, shortens and tapers the chin, adds cheek volume and lifts the mouth corners. The original Cove project stays available locally for comparison. The editor uses a relaxed weight shift. The Game GLB uses the exported A pose.

Export a textured Game GLB from the fitted project in Humanoit. Use the original English mesh names. Keep the source and its derived review files in a private working directory alongside the ARM64 viewer and assets/artlab/gouache.wgsl. The adapter needs Python with NumPy. Run these commands in that directory with game_fit.py from tools/artlab/mira.

~~~powershell
New-Item -ItemType Directory -Force assets/artlab/mira
python game_fit.py pearl-game.glb assets/artlab/mira/pearl.glb
.\artlab.exe --model artlab/mira/pearl.glb --shapes assets/artlab/mira/pearl.shapes --portrait --height 1.475 --distance 0.50 --yaw 0 --inspect --smile
~~~

Use F to switch framing, arrows to orbit, Space for the smile, and 1 or 2 for day or dusk. For repeatable screenshots omit --inspect and set --out with --phase 1.685 for closed eyes. For the grids use --distance 3 with --span 0.41 --height 1.475 for portraits or --span 1.81 --height 0.8 for figures. Set --yaw from 0 to 315 in steps of 45.

The original 52-joint export has 51 facial shapes. On the tested Adreno Vulkan adapter the meshes with morph targets disappeared while clothing rendered. Removing the targets from the draw fixed the missing surfaces. The adapter retains the skeleton and writes sparse rest positions plus blink, smile and glance displacements to a companion file. Artlab updates positions on the CPU. Normals stay at rest and the hair cards are static. The adapter also widens the bob and adds vertex color under the part. Hair edges remain angular, especially in profile. The public tools archive excludes the character, textures and expression data.

## Tide likeness and groom

Use the current [Humanoit recipe](../../../tools/artlab/mira/humanoit.mjs) with project name Tide. In the editor choose Game GLB with textures and strand geometry. The source groom uses the native bob design. The final Bevy fit adds guide grouping, the amber slide, a scalp tint, the lower-face correction and freckles. Keep the original GLB and the adapted files local.

~~~powershell
node tools/artlab/mira/humanoit.mjs Tide --fit
~~~

Run the following from the extracted tools folder with the exported tide-game.glb and NumPy available.

~~~powershell
New-Item -ItemType Directory -Force assets/artlab/mira
python game_fit.py tide-game.glb assets/artlab/mira/tide.glb
.\Mira.cmd
~~~

### Matching the concept

The concept front cell is 443 pixels high. Its pupil centers are approximately (212,181) and (289,181) in the source sheet, with the chin at y=315. Register the view by the midpoint of the pupils, then check the brow, nose, lip seam and chin at one scale. In the previous comparison a crop clamp silently moved the concept center from x=251 to x=221. The corrected comparison uses the full sheet for horizontal registration. The front view guides the vertical fit and the profiles check projection. This follows [Epic’s guidance on front frames and selective markers](https://dev.epicgames.com/documentation/metahuman/metahuman-identity-asset). The points are manual estimates on illustrations, not a scan.

Use --height 1.443 --span 0.382 --distance 3 for the portrait orbit, then --height 0.80 --span 1.81 --distance 3 for the body. Rotate --yaw in 45 degree steps without changing scale. At 443 pixels the new front view places the eyes about 76 pixels apart, the lip seam near y=260 and the chin near y=315. The concept lip seam is near y=262. Keep the other angles visible to judge the silhouette and ear placement.

### Hair

The original card export left hard polygons at the curl edges. Tide uses 11,500 tapered strips, one per strand. The adapter groups strands by their path at four points along the shaft and attracts them toward 148 guides with different weights at the roots, midpoints and tips. This adapts the [guide-index and shape controls in Blender’s Clump Hair Curves](https://docs.blender.org/manual/en/4.4/modeling/geometry_nodes/hair/guides/clump_hair_curves.html). Per-strand color and width break up highlights. The amber slide uses the same skull joint. The guide count and width are review choices for this groom. The ends still separate more than the drawn curls and the fringe has less volume. Hair physics and full expression playback remain outside this viewer.
