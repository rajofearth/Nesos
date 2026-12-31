# Mira in the courtyard

For an optional replay, run `python stories/sea-remembers/experiments/restore.py` from the workspace root first. It restores the mesh and two generator inputs as ignored local files. In a shallow clone, first run `git fetch origin tag experiments/mira-2026-12-30`.

> Archived character experiment. The face and body were rejected. Keep these files for comparison only.

[Smile](study3-smile.png) · [Neutral](study3-portrait.png) · [Front](study3-front.png) · [Dusk](study3-sunset.png) · [Courtyard](study3-lane.png)

Run from the `stories/sea-remembers` folder in PowerShell.

~~~powershell
$env:WGPU_BACKEND='vulkan'
cargo run --release --locked --target aarch64-pc-windows-msvc --bin artlab -- --together --focus --inspect
~~~

Arrow keys orbit the portrait. WASD moves the camera, Q/E change elevation and R resets the view. Space blends a small asymmetric smile into the neutral mesh. 1 and 2 switch daylight and dusk. Escape closes the lab. Use --smile to start smiling. Replace --inspect with --out target/mira.png to capture. Use --focus-distance in metres or --aperture to tune the optional depth of field.

The character is a high-density bust. The [builder](../../../tools/artlab/mira/build.py) samples the painted turnaround onto sculpted geometry. The separate actor shading path avoids world-anchored pigment and the courtyard lamp mask. The mouth, cheek and lower lid motion is a reversible local mesh deformation tuned to these exact sculpt coordinates. It has no jaw, teeth, gaze control, normal updates or speech rig. Some shadows remain baked into the painted texture. This close-up is an art test only.

## Portrait revision 2

[Packaged render](mira-v2.png). Revised cheek, chin and neck proportions, hair wisps, eye registration and smile. The gaze is painted and does not follow the camera. Build the ARM64 release binary as above, then run python tools/artlab/package_mira.py to create and smoke-test the standalone ZIP.
