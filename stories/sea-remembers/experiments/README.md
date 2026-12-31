# Character experiments · closed

For an optional replay, run `python stories/sea-remembers/experiments/restore.py` from the workspace root first. It restores the mesh and two generator inputs as ignored local files. In a shallow clone, first run `git fetch origin tag experiments/mira-2026-12-30`.

The face and body did not work for the creator. Mira stays in the story. These models have no approval for use as final character designs. The courtyard, house, steps, lighting and material work stand separately.

[Face comparison](../docs/sea-remembers/artlab/mira-face-grid.jpg) · [Body comparison](../docs/sea-remembers/artlab/mira-body-grid.jpg) · [Portrait tests](../docs/sea-remembers/artlab/portrait.md) · [Model notes and rights](../docs/sea-remembers/artlab/mira-v3.md)

The [source tools](../tools/artlab/mira/README.md), [Iona variant](../tools/artlab/mira/iona.py), [study mesh](https://github.com/rajofearth/Nesos/blob/606fff148353b90a9bb6d15f564233309898d94d/assets/artlab/mira/mira.glb) and [MakeHuman notice](../tools/artlab/mira/mpfb/LICENSE.ASSETS.md) remain available for reproduction. The default courtyard loads without a character. For an explicit comparison use `cargo run --locked --release --bin artlab -- --together --focus --inspect`.

The [original checkpoint](https://github.com/rajofearth/Nesos/tree/experiments/mira-2026-12-30) preserves the pre-workspace layout. Keep future character proposals separate until reviewed against the environment.
