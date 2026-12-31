# Ferry deck study

[Original coastal capture](ferry-coast-study.png) from the island branch at 709a4bc. This branch has a river instead of that coastline. Run the same static deck on the river with:

    cargo run --release --locked --bin downs -- --smoke --deck-study --clean --res 1280x720 --quality high --out target/main-deck.png

The camera is fixed for material review. Normal play is unchanged. This study has no ferry movement or boarding collision. The campaign needs its own character, lighting and painted material tests.

The 1K diffuse maps are PNG conversions of Poly Haven [Weathered Brown Planks](https://polyhaven.com/a/weathered_brown_planks), [Blue Metal Plate](https://polyhaven.com/a/blue_metal_plate) and [Rusty Metal 02](https://polyhaven.com/a/rusty_metal_02), all [CC0](https://polyhaven.com/license).
