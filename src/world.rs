use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    mesh::Indices,
    prelude::*,
    render::render_resource::PrimitiveTopology,
};
// One continuous moisture field for the ground, near ribbons and streamed tufts.
pub fn dryness(x: f32, z: f32, h: f32) -> f32 {
    let exposure = (h * 0.32).clamp(0., 1.);
    (0.10
        + 0.23 * exposure
        + 0.12 * ((x - river(z)).abs() / 16.).min(1.)
        + 0.28 * noise(x * 0.085, z * 0.085)
        + 0.13 * noise(x * 0.43, z * 0.43))
    .clamp(0., 0.81)
}
pub fn grass_color(d: f32) -> Vec3 {
    Vec3::new(0.028, 0.069, 0.021).lerp(Vec3::new(0.154, 0.141, 0.055), d)
}
pub fn river(z: f32) -> f32 {
    noise(z * 0.013, 41.) * 34. * ((z.abs() - 29.) / 65.).clamp(0., 1.)
        + 3.7 * (z * 0.22).sin()
        + 1.4 * (z * 0.38).sin()
}
pub fn noise(x: f32, z: f32) -> f32 {
    let f = |a: i32, b: i32| {
        let mut n = (a as u32).wrapping_mul(374761393) ^ (b as u32).wrapping_mul(668265263);
        n = (n ^ (n >> 13)).wrapping_mul(1274126177);
        (n ^ (n >> 16)) as f32 / 2147483648. - 1.
    };
    let (i, j) = (x.floor() as i32, z.floor() as i32);
    let s = |v: f32| v * v * (3. - 2. * v);
    let (u, v) = (s(x - x.floor()), s(z - z.floor()));
    (f(i, j) * (1. - u) + f(i + 1, j) * u) * (1. - v)
        + (f(i, j + 1) * (1. - u) + f(i + 1, j + 1) * u) * v
}
pub fn fern(x: f32, z: f32) -> &'static str {
    if cfg!(feature = "firstone") {
        let i = ((x * 11. + z * 29.).floor() as i32).rem_euclid(3) as usize;
        [
            "embedded://nesos/firstone/fernA.glb#Scene0",
            "embedded://nesos/firstone/fernB.glb#Scene0",
            "embedded://nesos/firstone/fernC.glb#Scene0",
        ][i]
    } else {
        "rocks/fern_02/fern_02.gltf#Scene0"
    }
}
pub fn burial() -> f32 {
    // Imported rocks are centered on their bounds. The flatter variants
    // have only 0.32 units above their centre before scaling.
    if cfg!(feature = "firstone") {
        0.055
    } else {
        0.24
    }
}
pub fn stone(x: f32, z: f32, ledge: bool) -> &'static str {
    if cfg!(feature = "firstone") {
        let i = ((x * 19. + z * 37.).floor() as i32).rem_euclid(3) as usize;
        return [
            "embedded://nesos/firstone/rockA.glb#Scene0",
            "embedded://nesos/firstone/rockB.glb#Scene0",
            "embedded://nesos/firstone/rockC.glb#Scene0",
        ][i];
    }
    if ledge {
        "rocks/boulder_01/ledge.gltf#Scene0"
    } else {
        "rocks/boulder_01/stone.gltf#Scene0"
    }
}
#[cfg(feature = "firstone")]
fn relief(x: f32, z: f32) -> f32 {
    const DATA: &[u8; 513 * 513 * 4] = include_bytes!("firstone/relief.bin");
    let axis = |p: f32| 512. - ((p * 0.512 + 256.).rem_euclid(1024.) - 512.).abs();
    let (a, b) = (axis(x), axis(z));
    let (i, j) = ((a as usize).min(511), (b as usize).min(511));
    let at = |u: usize, v: usize| {
        let k = (v * 513 + u) * 4;
        f32::from_le_bytes(DATA[k..k + 4].try_into().unwrap())
    };
    let row = |v| at(i, v) + (at(i + 1, v) - at(i, v)) * (a - i as f32);
    row(j) + (row(j + 1) - row(j)) * (b - j as f32)
}
fn ease(v: f32) -> f32 {
    let t = v.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// West of the grove the valley opens into chalk downs and a reed-fringed lake.
// Keep boundaries in world coordinates so adjoining tiles sample the same field.
pub fn openness(x: f32, z: f32) -> f32 {
    let west = ease((-x - 31. + 9. * noise(x * 0.025, z * 0.025)) / 44.);
    let clearing = ease((noise(x * 0.012 + 23., z * 0.012) - 0.10) * 2.8);
    let breaks = ease((noise(x * 0.031 + 7., z * 0.031) - 0.14) * 3.4);
    (west * (1. - 0.89 * breaks)).max(clearing * ease((x.abs().max(z.abs()) - 30.) / 28.))
}

fn district(x: f32, z: f32, base: f32) -> f32 {
    if x < -30. {
        let weight = ease((-x - 30.) / 38.);
        let undulation = noise(x * 0.018, z * 0.018);
        let wash = noise(x * 0.052, z * 0.052);
        let down = 3.4 + 2.5 * undulation + 0.52 * wash + 0.08 * noise(x * 0.24, z * 0.24);
        let q = Vec2::new((x + 105.) / 34., (z - 12.) / 25.);
        let shore = (q.length() - 1.) * 25. + 3.6 * wash + 1.1 * noise(x * 0.13, z * 0.13);
        let shelf = shore * 0.088 + 0.005 * shore * shore.abs();
        let pond = (1. - noise(x * 0.039 + 11., z * 0.039)) * 5.4 - 1.42;
        let low = down
            .min(shelf.max(-3.6))
            .min(pond + ease((z + 16.) / 23.) * 5.);
        return base.lerp(low, weight);
    }
    if x > 44. {
        let warp = noise(x * 0.045, z * 0.045) * 0.09;
        let peak = noise(x * 0.027 + 5., z * 0.028) + warp;
        let tower = ease((peak - 0.19) / 0.39);
        return base + ease((x - 44.) / 35.) * tower * (18. + 6. * noise(x * 0.09, z * 0.09));
    }
    base
}

#[test]
fn lake_and_downs_are_traversable() {
    assert!(height(-105., 12.) < -2.);
    assert!(height(-150., 12.) > 0.);
    assert!(openness(-105., 12.) > 0.9);
    for x in [-30., 44.] {
        assert!((height(x - 0.001, 17.) - height(x + 0.001, 17.)).abs() < 0.02);
    }
}

pub fn height(x: f32, z: f32) -> f32 {
    let d = (x - river(z)).abs() - 3.45 - 0.85 * noise(z * 0.052, 17.)
        + noise(x * 0.55, z * 0.55) * 0.56;
    // Secondary channels converge on the main channel at staggered valley outlets.
    let reach = (z / 120.).floor();
    let side = if (reach as i32) & 1 == 0 { 1. } else { -1. };
    let run = (x - river(z)) * side;
    let upstream = (run / 68.).clamp(0., 1.);
    let branch =
        (z - reach * 120. - 33. - upstream * 48. - noise(x * 0.057, reach + 33.) * 5.).abs();
    let channel = branch - (1.85 - 1.23 * upstream) + ((run - 65.).max(0.) + (-run).max(0.));
    let bank = d * if d < 0. { 0.16 } else { 0.31 } + noise(x * 1.7, z * 1.7) * 0.045;
    let hill = (d - 4.).max(0.) * (0.17 + 0.11 * noise(x * 0.09, z * 0.09));
    let warp = noise(x * 0.032 + 7., z * 0.032) * 8.;
    let valley = (d / 17.).clamp(0., 1.);
    let rise = valley
        * valley
        * (3. - 2. * valley)
        * (1.7
            + 1.5 * noise((x + warp) * 0.047, z * 0.042)
            + 0.45 * noise(x * 0.12, (z - warp) * 0.12));
    let mix = ((x.abs().max(z.abs()) - 28.8) / 25.).clamp(0., 1.);
    let mix = mix * mix * (3. - 2. * mix);
    let field = 0.72 + 0.34 * noise(x * 0.17, z * 0.17) + 0.09 * noise(x * 0.7, z * 0.7);
    let hills = (d.max(0.) / 28.).min(1.)
        * (5. + 4.6 * noise(x * 0.024, z * 0.024) + 2. * noise(x * 0.066, z * 0.066)).max(0.);
    let wild = bank.min(field + hills + rise * 0.58);
    let home = bank
        .min(0.83 + hill + 0.33 * noise(x * 0.29, z * 0.29) + 0.09 * noise(x * 1.2, z * 1.2))
        + rise;
    let bed = home * (1. - mix) + wild * mix;
    #[cfg(feature = "firstone")]
    let bed = {
        let weight = ((d - 3.) / 19.).clamp(0., 1.);
        bed + weight * weight * (3. - 2. * weight) * relief(x, z) * 0.52
    };
    let pool = ((-d - 1.35) * 0.65).clamp(0., 1.) * (0.5 + 0.5 * (z * 0.13).cos());
    let basin = (noise(x * 0.019, z * 0.019) - 0.49).max(0.) * 25.;
    let ground = bed - 1.65 * pool * mix - mix * basin * (d / 14.).clamp(0., 1.);
    let cut = channel * 0.34 + upstream.powi(4) * 0.42;
    let blend = (1. - (ground - cut).abs() / 0.75).max(0.);
    district(x, z, ground.min(cut) - 0.1875 * blend * blend)
}
pub fn texture(assets: &AssetServer, path: &'static str) -> Handle<Image> {
    #[cfg(feature = "firstone")]
    let path = match path {
        "coast_sand_rocks_02.png" => "embedded://nesos/firstone/gravel.png",
        "forest_ground_04.png" => "embedded://nesos/firstone/soil.png",
        "rock_face_03.png" | "rocky_terrain_02.png" => "embedded://nesos/firstone/rock.png",
        "needles.png" | "forest_leaves_03.png" => "embedded://nesos/firstone/heather.png",
        "mossy_rock.png" => "embedded://nesos/firstone/moss.png",
        "grass_ground.png" => "embedded://nesos/firstone/turf.png",
        "bark_brown_02.png" => "embedded://nesos/firstone/bark.png",
        _ => path,
    };
    assets.load_with_settings(path, |s: &mut ImageLoaderSettings| {
        s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..default()
        })
    })
}
pub fn spawn(
    c: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    assets: &AssetServer,
    lighting: &crate::rendering::Lighting,
) {
    let materials = [
        "river_pebbles.png",
        "grass_ground.png",
        "rock_face_03.png",
        "needles.png",
    ]
    .map(|p| {
        let mut mat = StandardMaterial {
            base_color_texture: Some(texture(assets, p)),
            perceptual_roughness: if p.starts_with("river") { 0.42 } else { 0.92 },
            ..default()
        };
        if p.starts_with("river") {
            lighting.gravel.apply(&mut mat);
        } else {
            lighting.ground.apply(&mut mat);
        }
        mats.add(mat)
    });
    for tile in 0..16 {
        let (n, step, ox, oz) = (
            72usize,
            0.2,
            (tile % 4) as f32 * 14.4 - 28.8,
            (tile / 4) as f32 * 14.4 - 28.8,
        );
        let sample = height;
        let mut pos = Vec::new();
        let mut normals = Vec::new();
        let mut uv = Vec::new();
        let mut colors = Vec::new();
        let mut groups: [Vec<u32>; 4] = default();
        for j in 0..=n {
            for i in 0..=n {
                let x = ox + i as f32 * step;
                let z = oz + j as f32 * step;
                let y = sample(x, z);
                let normal = Vec3::new(
                    sample(x - step, z) - sample(x + step, z),
                    2. * step,
                    sample(x, z - step) - sample(x, z + step),
                )
                .normalize();
                pos.push([x, y, z]);
                normals.push(normal.to_array());
                let size = if y < 0.25 { 1.35 } else { 2.4 };
                uv.push([(x + y * 0.34) / size, (z + y * 0.65) / size]);
                let v =
                    (0.72 + 0.23 * noise(x * 0.11, z * 0.11) + 0.14 * noise(x * 0.43, z * 0.43))
                        * if y < 0.25 { 0.62 } else { 1. };
                colors.push(if x < -11. + noise(x * 0.5, z * 0.5) * 1.5 {
                    [v * 0.89, v * 0.73, v * 0.54, 1.]
                } else if y > 0.22 {
                    [v * 0.41, v * 0.62, v * 0.22, 1.]
                } else {
                    // Wet darkened river pebbles near/below waterline with rich natural stone contrast.
                    let wet_depth = ((-y) * 0.55).clamp(0., 0.35);
                    [
                        v * (0.94 - wet_depth * 0.30),
                        v * (0.93 - wet_depth * 0.22),
                        v * (0.90 - wet_depth * 0.16),
                        1.,
                    ]
                });
                if i < n && j < n {
                    let k = (j * (n + 1) + i) as u32;
                    let l = k + n as u32 + 1;
                    let g = if x < -11. + noise(x * 0.5, z * 0.5) * 1.5 && y > 0.26 {
                        3
                    } else if normal.y < 0.72 || y > 19. {
                        2
                    } else if y < 0.23 + 0.1 * noise(x * 0.3, z * 0.3) {
                        0
                    } else {
                        1
                    };
                    groups[g].extend([k, l, k + 1, k + 1, l, l + 1]);
                }
            }
        }
        for (g, indices) in groups.into_iter().enumerate() {
            if indices.is_empty() {
                continue;
            }
            let mut mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            );
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos.clone());
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals.clone());
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv.clone());
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors.clone());
            mesh.insert_indices(Indices::U32(indices));
            let _ = mesh.generate_tangents();
            c.spawn((
                Name::new(format!("Terrain {tile}/{g}")),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials[g].clone()),
            ));
        }
    }

    let stick = meshes.add(Cylinder::new(1., 1.).mesh().resolution(5));
    let wood = mats.add(Color::srgb(0.24, 0.16, 0.095));
    for i in 0..200 {
        let t = i as f32;
        let x = -11.8 - (t * 5.78) % 13.;
        let z = 22. - (t * 3.452) % 44.;
        let end =
            Vec2::new(x, z) + Vec2::from_angle(t * 1.742) * (0.18 + 0.69 * (t * 0.47).sin().abs());
        let a = Vec3::new(x, height(x, z) + 0.026, z);
        let b = Vec3::new(end.x, height(end.x, end.y) + 0.026, end.y);
        let radius = 0.008 + 0.019 * (t * 1.41).cos().abs();
        c.spawn((
            Name::new("Deadfall"),
            Mesh3d(stick.clone()),
            MeshMaterial3d(wood.clone()),
            Transform::from_translation((a + b) * 0.5)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()))
                .with_scale(Vec3::new(radius, a.distance(b), radius)),
        ));
    }
    for i in 0..124 {
        let t = i as f32;
        let z = 21. - (t * 1.567) % 42.;
        let side = if i % 2 == 0 { 1. } else { -1. };
        let x = river(z) + side * (3.5 + (t * 4.42).sin() * 0.76);
        let h = height(x, z);
        let size = 0.075 + 0.47 * (t * 1.87).sin().abs().powi(6);
        c.spawn((
            crate::avatar::Prop { fern: false },
            SceneRoot(assets.load(stone(x, z, false))),
            Transform::from_xyz(x, h - size * burial(), z)
                .with_scale(Vec3::new(size * 1.5, size * 0.78, size))
                .with_rotation(Quat::from_rotation_y(t * 1.8)),
        ));
    }
    for (x, z, size) in [
        (-7.7, 13.4, 0.74),
        (-6.9, 13.5, 0.41),
        (7., 6., 1.3),
        (6., 6.2, 0.8),
        (-9., 2., 2.4),
        (-8., 3., 1.1),
        (2., -8., 1.9),
    ] {
        c.spawn((
            crate::avatar::Prop { fern: false },
            SceneRoot(assets.load(stone(x, z, true))),
            Transform::from_xyz(x, height(x, z) - size * burial(), z)
                .with_scale(Vec3::splat(size))
                .with_rotation(Quat::from_rotation_y(z)),
        ));
    }
    for i in 0..40 {
        let z = 18. - (i as f32 * 2.64) % 38.;
        let x = river(z)
            + if i % 2 == 0 { 1. } else { -1. } * (5.3 + 2.4 * (i as f32 * 1.16).sin().abs());
        c.spawn((
            crate::avatar::Prop { fern: true },
            SceneRoot(assets.load(fern(x, z))),
            Transform::from_xyz(x, height(x, z) - 0.04, z)
                .with_rotation(Quat::from_rotation_y(z))
                .with_scale(Vec3::splat(0.85)),
        ));
    }
}
