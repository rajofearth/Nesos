use std::{fs, io, path::PathBuf};

/// Keep the downloaded executable independent of its working directory.
pub fn install() -> io::Result<String> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?)
        .join("Nesos");
    let folder = root.join(env!("CARGO_PKG_VERSION"));
    let files: &[(&str, &[u8])] = &[
        ("assets/grip04.glb", include_bytes!("../assets/grip04.glb")),
        ("assets/grip05.glb", include_bytes!("../assets/grip05.glb")),
        ("assets/grip07.glb", include_bytes!("../assets/grip07.glb")),
        ("assets/torch.glb", include_bytes!("../assets/torch.glb")),
        (
            "assets/Female_Adult_04.glb",
            include_bytes!("../assets/Female_Adult_04.glb"),
        ),
        (
            "assets/Female_Adult_07.glb",
            include_bytes!("../assets/Female_Adult_07.glb"),
        ),
        (
            "assets/Male_Adult_05.glb",
            include_bytes!("../assets/Male_Adult_05.glb"),
        ),
        (
            "Rocketbox-LICENSE.md",
            include_bytes!("../docs/Rocketbox-LICENSE.md"),
        ),
        (
            "assets/bark_brown_02.png",
            include_bytes!("../assets/bark_brown_02.png"),
        ),
        ("assets/bough.png", include_bytes!("../assets/bough.png")),
        (
            "assets/river_pebbles.png",
            include_bytes!("../assets/river_pebbles.png"),
        ),
        (
            "assets/coast_sand_rocks_02.png",
            include_bytes!("../assets/coast_sand_rocks_02.png"),
        ),
        (
            "assets/forest_ground_04.png",
            include_bytes!("../assets/forest_ground_04.png"),
        ),
        ("assets/soil.wgsl", include_bytes!("../assets/soil.wgsl")),
        ("assets/sky.wgsl", include_bytes!("../assets/sky.wgsl")),
        ("assets/ridge.wgsl", include_bytes!("../assets/ridge.wgsl")),
        ("assets/grass.wgsl", include_bytes!("../assets/grass.wgsl")),
        (
            "assets/foliage.wgsl",
            include_bytes!("../assets/foliage.wgsl"),
        ),
        (
            "assets/needles.png",
            include_bytes!("../assets/needles.png"),
        ),
        (
            "assets/rock_face_03.png",
            include_bytes!("../assets/rock_face_03.png"),
        ),
        (
            "assets/rocks/boulder_01/ledge.bin",
            include_bytes!("../assets/rocks/boulder_01/ledge.bin"),
        ),
        (
            "assets/rocks/boulder_01/ledge.gltf",
            include_bytes!("../assets/rocks/boulder_01/ledge.gltf"),
        ),
        (
            "assets/rocks/boulder_01/stone.bin",
            include_bytes!("../assets/rocks/boulder_01/stone.bin"),
        ),
        (
            "assets/rocks/boulder_01/stone.gltf",
            include_bytes!("../assets/rocks/boulder_01/stone.gltf"),
        ),
        (
            "assets/rocks/boulder_01/textures/boulder_01_arm_1k.png",
            include_bytes!("../assets/rocks/boulder_01/textures/boulder_01_arm_1k.png"),
        ),
        (
            "assets/rocks/boulder_01/textures/boulder_01_diff_1k.png",
            include_bytes!("../assets/rocks/boulder_01/textures/boulder_01_diff_1k.png"),
        ),
        (
            "assets/rocks/boulder_01/textures/boulder_01_nor_gl_1k.png",
            include_bytes!("../assets/rocks/boulder_01/textures/boulder_01_nor_gl_1k.png"),
        ),
        (
            "assets/rocks/fern_02/fern_02.bin",
            include_bytes!("../assets/rocks/fern_02/fern_02.bin"),
        ),
        (
            "assets/rocks/fern_02/fern_02.gltf",
            include_bytes!("../assets/rocks/fern_02/fern_02.gltf"),
        ),
        (
            "assets/rocks/fern_02/textures/fern_02_arm_1k.png",
            include_bytes!("../assets/rocks/fern_02/textures/fern_02_arm_1k.png"),
        ),
        (
            "assets/rocks/fern_02/textures/fern_02_diff_1k.png",
            include_bytes!("../assets/rocks/fern_02/textures/fern_02_diff_1k.png"),
        ),
        (
            "assets/rocks/fern_02/textures/fern_02_nor_gl_1k.png",
            include_bytes!("../assets/rocks/fern_02/textures/fern_02_nor_gl_1k.png"),
        ),
        ("assets/brook.ogg", include_bytes!("../assets/brook.ogg")),
        ("assets/canopy.ogg", include_bytes!("../assets/canopy.ogg")),
        ("assets/breeze.ogg", include_bytes!("../assets/breeze.ogg")),
        (
            "assets/rocky_terrain_02.png",
            include_bytes!("../assets/rocky_terrain_02.png"),
        ),
        (
            "assets/grass_ground.png",
            include_bytes!("../assets/grass_ground.png"),
        ),
        (
            "assets/forest_leaves_03.png",
            include_bytes!("../assets/forest_leaves_03.png"),
        ),
        (
            "assets/mossy_rock.png",
            include_bytes!("../assets/mossy_rock.png"),
        ),
        ("assets/water.wgsl", include_bytes!("../assets/water.wgsl")),
    ];
    for &(name, data) in files {
        let path = folder.join(name);
        if fs::read(&path).is_ok_and(|b| b == data) {
            continue;
        }
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, data)?;
    }
    std::env::set_current_dir(&root)?;
    Ok(folder.join("assets").to_string_lossy().into_owned())
}
