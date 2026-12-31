# Nēsos

Two stories share a Rust workspace. Each has its own source, assets, tools and production notes.

## [The Island](stories/island/README.md)

Walk from a windy meadow through the woods to the river and the coast. Watch the light change on the grass, follow the fish into shallow water and look for ducks, deer, foxes and rabbits. This is the playable naturalistic island.

![River and meadow in the island renderer](stories/island/media/recovery-river.png)

[Watch the wake test · 4 seconds](stories/island/media/wake.mp4) · [River and sunset recordings](stories/island/docs/releases/v0.6.0.md) · [Coast](stories/island/media/recovery-coast.png) · [Survey map](stories/island/assets/survey_island.png)

## [The Sea Remembers](stories/sea-remembers/README.md)

You have one last summer visit before your family sells Grandma’s house. At night the sea pulls back. The steps you saw underwater lead down to a town where people still live. By morning, nobody remembers the girl who came with you.

![Painted stone courtyard, lane and steps in the Bevy art lab](stories/sea-remembers/docs/sea-remembers/artlab/lane-day.png)

[Courtyard at dusk](stories/sea-remembers/docs/sea-remembers/artlab/lane-dusk.png) · [Opening script](stories/sea-remembers/docs/sea-remembers/opening.md) · [Five nights and endings](stories/sea-remembers/docs/sea-remembers/README.md) · [Art direction](stories/sea-remembers/docs/sea-remembers/art-bible.md)

The courtyard is a lighting study. The ferry and quay are a separate movement test. The retreating tide and lower town are still in design. The character studies are archived experiments.

## Run from the workspace root

Install stable Rust and the native build tools for your platform. The tested Windows path uses Vulkan. The first release build compiles Bevy and can take several minutes.

~~~sh
cargo run --locked --release --bin downs
cargo run --locked --release --bin artlab -- --inspect --distance 9.5 --angle 0.25 --height 3.1 --z 2.6 --rise -0.145
cargo run --locked --release --bin homecoming
cargo test --locked --release --workspace --bins
~~~

On Windows ARM64, add `--target aarch64-pc-windows-msvc` before the program arguments. Cargo shares one lockfile and one build directory. Run asset generators inside their story folders. Keep local captures in `target/`.

[Production decisions and branch history](PRODUCTION.md) · [Earlier releases](https://github.com/rajofearth/Nesos/releases)
