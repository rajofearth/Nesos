# Mira head study

For an optional replay, run `python stories/sea-remembers/experiments/restore.py` from the workspace root first. It restores the mesh and two generator inputs as ignored local files. In a shallow clone, first run `git fetch origin tag experiments/mira-2026-12-30`.

> Archived character experiment. The face and body were rejected. Keep these files for comparison only.

The [expression study](../../../assets/artlab/mira/mira-character-study-v1.png) explores Mira at the start of a laugh. Look for the uneven pull at the mouth, the cheek lifting into the near eye, and the soft edge under the jaw. Keep the freckles denser across the bridge and upper cheeks, with warmer color near the ears and cooler halftones around the jaw.

The [neutral turnaround](../../../assets/artlab/mira/mira-neutral-turnaround-v1.png) is the reference for the chin-length bob, rounded cheeks, and amber elastic above Mira’s anatomical left ear. The large portrait places the elastic on the other side. Use that portrait for expression and brushwork. Use the turnaround for placement. Read the views as drawn approximations of volume. Check eye height, nose projection, jaw depth and scalp volume across cameras during sculpting.

These are 2D concept PNGs generated with built-in ImageGen from the project’s [early concept](../../../docs/sea-remembers/early-study.png). The [prompts](prompts.md) record both passes. The warm light and cool shadow are painted into these illustrations.

## Rebuild the static bust

Run `python tools/artlab/mira/build.py` from the `stories/sea-remembers` folder with NumPy, SciPy, Pillow and trimesh installed. The generator writes a temporary sibling file and replaces [mira.glb](https://github.com/rajofearth/Nesos/blob/606fff148353b90a9bb6d15f564233309898d94d/assets/artlab/mira/mira.glb) only after export.

The generator uses cross sections and local relief to shape the skull, cheeks, nose, lids and lips. It adds separate curved eye surfaces, lashes, ear folds, swept hair locks, flyaways, an elastic, neck and shirt. The embedded 1536 × 1536 atlas samples the neutral turnaround for skin, eyes, ears and cloth. Some painted shadows and catchlights remain fixed under changing light.

The bust faces +Z in metres with Y up. The eyes sit near (±0.031, 1.48, 0). Run `artlab.exe --model artlab/mira/mira.glb --height 1.445 --distance 0.48 --angle 0 --out target/mira-study.png` from `stories/sea-remembers`. For a three-quarter view use distance 0.4 and angle 0.65. For the ear profile use distance 0.08 and angle 6.

This is a high-density portrait study with open surfaces and intersecting locks. A gameplay mesh, movable eyes, facial shapes and rig remain open.
