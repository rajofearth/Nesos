# The Sea Remembers

[Back to Nēsos](../../README.md) · [Story and endings](docs/sea-remembers/README.md) · [Opening script](docs/sea-remembers/opening.md) · [Interactive island plan](docs/sea-remembers/island-plan.html)

Seven summers after your last visit, Mira brings you back to Grandma’s house. The tide takes her overnight. A hair tie in your pocket contradicts everyone who says you arrived alone.

## One staircase, two towns

The player should recognise the same steps from the ferry, Grandma’s roof and the exposed street below. By day, ask who owns the locked shop. At night, find the same door beneath the waterline. A shortcut opened below should change the next journey. The story covers five days and nights. The first chapter is still a script and a set of separate tests.

![Lane at eye level](docs/sea-remembers/artlab/lane-close.png)

## What exists

| Study | What to review | Limits |
| --- | --- | --- |
| [Courtyard and house](docs/sea-remembers/artlab/courtyard.md) | Limestone, shutters, two stairways, olive tree, pots, paving and adjoining façades in [daylight](docs/sea-remembers/artlab/lane-day.png) and [dusk](docs/sea-remembers/artlab/lane-dusk.png) | Static set. No interiors or collision. |
| [Materials](docs/sea-remembers/artlab/README.md) | Compare [standard shading](docs/sea-remembers/artlab/lane-standard.png) with [pigment strokes](assets/artlab/gouache.wgsl). Inspect the [ceramic study](docs/sea-remembers/artlab/ceramic.png). | World-space strokes suit fixed scenery. Moving surfaces need their own coordinates. |
| [Homecoming](docs/sea-remembers/benchmark.md) | Deck scale, seated sight lines, gangway, quay and stall clearance | Movement blockout. The placeholder art was rejected. |
| [Character archive](experiments/README.md) | Mira and Iona studies, pose, hair and expression tests | Neither face nor body is approved. |

Start with the [visual decision](docs/sea-remembers/direction.md), [art bible](docs/sea-remembers/art-bible.md) and [reference board](docs/sea-remembers/review.html). The setting is a fictional south Adriatic island in early summer 2006. Preserve the warm light, pale stone and legible silhouettes. The [concept sheet](docs/sea-remembers/early-study.png) is an illustration. The images above are engine captures.

## Run and rebuild

Use the [workspace commands](../../README.md#run-from-the-workspace-root). In the courtyard, WASD flies, Q and E change height, arrows turn and 1 and 2 switch lighting. In Homecoming, Space stands up. Use the arrow keys to turn and WASD to walk. Append `-- --bench` to the Homecoming command for the automated crossing.

Run the [house generator](tools/artlab/house/build_house.py) from this folder with NumPy, trimesh and Pillow installed. Keep the [atlas](assets/artlab/house/atlas.png) beside the [house mesh](assets/artlab/house/house.glb). Create a local `target` directory for captures when following older study commands here. Cargo writes compiled binaries under the workspace root.

## Next playable test

Connect the landing to the house and one flight of steps. Show both water levels from the same camera. Let the player walk down, unlock a return path and climb back. Test whether they recognise the street without a marker before adding more town blocks. See the [ferry references](docs/sea-remembers/ferry-study.md), [materials and sound](docs/sea-remembers/materials-sound.md), [cast brief](docs/sea-remembers/cast-study.md) and [original production plan](docs/sea-remembers/production.md).
