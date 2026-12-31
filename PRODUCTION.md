# Production record

Use the [island guide](stories/island/README.md) and [low-tide guide](stories/sea-remembers/README.md) for current work. Earlier build notes describe the version they shipped with. Historical performance numbers belong to their original hardware, resolution and camera.

## Decisions carried into main

| Source | Decision |
| --- | --- |
| Island checkpoint `606fff1` and previous main `320fc9f` | Keep the island coastline, animal and water systems, lighting, movement, survey and coastal deck camera. Preserve the [earlier deck capture and credits](stories/island/docs/ferry-deck.md). |
| Grass clarity `f8903cb` | Merge the fragment shader change. Keep near blade colour and limit edge blending to unresolved widths. |
| Movement `bdcec86` and river `48b541b` | Retain the source commits in history. The [integrated release](stories/island/docs/releases/v0.6.0.md) and later island fixes supersede the early player and water files. |
| [Browser prototype](https://github.com/rajofearth/Nesos/tree/f3b8394630d86ca2e0fd2315a4b2ddcc615300ed/three) | Preserve the WebGPU export and [browser build](https://github.com/rajofearth/Nesos/tree/f3b8394630d86ca2e0fd2315a4b2ddcc615300ed/web) together at their compatible source revision. The browser version omits animals. It has no role in the native build. |
| [Release media](https://github.com/rajofearth/Nesos/tree/9b3e8c1c11555d939c8f9ea0e92e8017a5d15397/v0.6.0) | Link the original before/after captures and recordings. Keep one copy of each media file. |
| The Crossing | Removed the radio sequence, rescue props, mission audio, sailing vessel, route marker and import scripts. Prior releases remain historical records. Homecoming’s passenger deck serves a different story. |
| [The Sea Remembers](stories/sea-remembers/README.md) | Keep the script, village plan, courtyard, house, lane, stairs, vegetation, painted material work and ferry movement prototype. [Character experiments](stories/sea-remembers/experiments/README.md) remain opt-in. |

## Keeping builds separate

Each story owns its source, assets, notices and generators. Keep shared build configuration at the root. Cargo writes to `target/`. Use a story’s own working directory for asset scripts. Only the island package goes through the Downs Windows workflow. Check its extracted executable with the packaged assets before publishing.

The character base mesh and skin weights account for 204,945 lines in the original checkpoint diff. They and the 32 MB study mesh live at the [experiment tag](https://github.com/rajofearth/Nesos/tree/experiments/mira-2026-12-30). The [restore script](stories/sea-remembers/experiments/restore.py) reads the original Git objects on demand. Renaming tracked files keeps their Git objects intact. Avoid checking in rendered variants, native binaries, raw logs or new copies of reference repositories. Put a selected capture next to the decision it documents. Link longer recordings from their release.
