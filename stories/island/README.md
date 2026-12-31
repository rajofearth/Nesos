# The Island

[Back to Nēsos](../../README.md) · [Engineering](docs/engineering.md) · [Sources and rights](docs/resources.md) · [Build history](docs/previous-builds.md)

Run `cargo run --locked --release --bin downs`. WASD moves, Shift sprints and the mouse looks around. V changes perspective. J cycles the cove map, island map and closed view. The white dot marks your position. Esc opens settings.

![Estuary and shallows](media/recovery-estuary.png)

## What to preserve

* **Light and land.** Keep the day cycle, weather, moving cloud shadows, woodland canopy and wind through individual grass blades. The [grass shader](assets/downs_grass.wgsl) keeps resolved blades sharp and blends distant blades into the turf only when their width falls below a pixel.
* **Water and wildlife.** The [river simulation](src/downs/river_life.rs) connects wading, current and schooling fish. [Coastal water](src/downs/coast.rs) handles the shelf and surf. [Wildlife](src/downs/fauna.rs) belongs to the landscape. Check the [wake clip](media/wake.mp4) and [earlier river and sunset footage](docs/releases/v0.6.0.md).
* **Exploration.** The radio route is retired. The [static deck](docs/ferry-deck.md) remains available for camera and material checks with `--smoke --deck-study`. The [world blueprint](docs/architecture/island-world-blueprint.md) describes future work.

## Build and review

From the workspace root, run `cargo test --locked --release --bin downs`. For a repeatable river view run `cargo run --locked --release --bin downs -- --smoke --river --quality high --out target/river.png`. Check the coast with `--coast` and the animals with `--fauna`.

After changing terrain, run `cargo test --locked --release --bin downs bake_survey -- --ignored --nocapture` from this folder. Inspect both baked maps before committing. The original `nesos` executable and PowerShell scripts cover the earlier forest prototype. See [rendering studies](docs/rendering-study.md) for its optional local assets.

For Windows distribution, build `downs` in release mode with an explicit MSVC target. Run `python tools/package_downs.py arm64` or `python tools/package_downs.py x64` here. The packager includes this story’s tracked assets, notices and [release notes](docs/releases/v0.7.0-alpha.5.md).
