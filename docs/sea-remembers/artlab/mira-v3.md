# Mira, third study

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

Use Python with NumPy, SciPy, Pillow and trimesh. Run from the repository root on Windows ARM64.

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
