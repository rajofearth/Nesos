use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    mesh::Indices,
    prelude::*,
    render::render_resource::PrimitiveTopology,
};
pub fn river(z: f32) -> f32 {
    12. + 14. * (z * 0.033 - 0.95).sin() + 7. * (z * 0.067).sin()
}
fn noise(x: f32, z: f32) -> f32 {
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
pub fn height(x: f32, z: f32) -> f32 {
    let d = (x - river(z)).abs();
    let r = (x * x + z * z).sqrt();
    let coast = (239. - r + noise(x * 0.03, z * 0.03) * 6.) * 0.115;
    let bank = (d - 7.5 + noise(x * 0.19, z * 0.19) * 1.45) * 0.37;
    let relief = 0.65 * noise(x * 0.09, z * 0.09)
        + 3. * noise(x * 0.03, z * 0.03)
        + 0.12 * noise(x * 0.58, z * 0.58);
    let hills = 3.8 + relief + (d - 24.).max(0.) * (0.13 + 0.09 * noise(x * 0.012, z * 0.012));
    let beach = coast.min(bank).min(hills) + noise(x * 0.36, z * 0.36) * 0.11;
    let ridge = ((-z - 91.) * 0.84).clamp(0., 46.) + (x.abs() - 95.).max(0.) * 0.4;
    let rock = (ridge - 6. + noise(x * 0.032, z * 0.032) * 7.).max(0.)
        * (1. + noise(x * 0.065, z * 0.065) * 0.22);
    (beach + rock * ((250. - r) / 40.).clamp(0., 1.) * ((d - 9.) / 14.).clamp(0., 1.)).max(-6.)
}
pub fn texture(assets: &AssetServer, path: &'static str) -> Handle<Image> {
    assets.load_with_settings(path, |s: &mut ImageLoaderSettings| {
        s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..default()
        })
    })
}
fn mountain(x: f32, z: f32) -> f32 {
    let r = x.hypot(z);
    let mut a = 0.;
    let mut f = 0.003;
    for _ in 0..7 {
        a += (1. - noise(x * f, z * f).abs()) * 0.36 / f;
        f *= 2.07;
    }
    ((r - 285.) * 0.48).clamp(0., 175.) * (0.28 + a / 175.) - 15. - (z + 50.).max(0.) * 0.7
}
pub fn spawn(
    c: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    assets: &AssetServer,
) {
    let materials = [
        "coast_sand_rocks_02.png",
        "forest_ground_04.png",
        "rock_face_03.png",
    ]
    .map(|p| {
        mats.add(StandardMaterial {
            base_color_texture: Some(texture(assets, p)),
            perceptual_roughness: 0.92,
            ..default()
        })
    });
    for tile in 0..17 {
        let far = tile == 16;
        let (n, step, ox, oz) = if far {
            (360usize, 6., -1080., -1080.)
        } else {
            (
                160,
                0.8,
                (tile % 4) as f32 * 128. - 256.,
                (tile / 4) as f32 * 128. - 256.,
            )
        };
        let sample = if far { mountain } else { height };
        let mut pos = Vec::new();
        let mut normals = Vec::new();
        let mut uv = Vec::new();
        let mut colors = Vec::new();
        let mut groups: [Vec<u32>; 3] = default();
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
                let size = if far { 46. } else { 4. };
                uv.push([(x + y * 0.34) / size, (z + y * 0.65) / size]);
                let v =
                    (0.72 + 0.23 * noise(x * 0.11, z * 0.11) + 0.14 * noise(x * 0.43, z * 0.43))
                        * if y < 0.25 { 0.45 } else { 1. };
                colors.push(if far {
                    [v * 0.45, v * 0.56, v * 0.68, 1.]
                } else if y > 0.85 && y < 16. {
                    [v * 0.58, v * 0.86, v * 0.48, 1.]
                } else {
                    [v, v, v * 0.93, 1.]
                });
                if i < n && j < n {
                    let k = (j * (n + 1) + i) as u32;
                    let l = k + n as u32 + 1;
                    let g = if far || normal.y < 0.72 || y > 19. {
                        2
                    } else if y < 0.74 + 0.27 * noise(x * 0.3, z * 0.3) {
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
            c.spawn((
                Name::new(format!("Terrain {tile}/{g}")),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials[g].clone()),
            ));
        }
    }
    for i in 0..65 {
        let z = 218. - (i as f32 * 13.75) % 370.;
        let x =
            river(z) + if i % 2 == 0 { 1. } else { -1. } * (6.5 + (i as f32 * 1.53).sin() * 2.4);
        let h = height(x, z);
        let scale = 0.6 + (i as f32 * 42.).sin().abs() * 1.6;
        c.spawn((
            SceneRoot(assets.load("rocks/boulder_01/boulder_01.gltf#Scene0")),
            Transform::from_xyz(x, h - 0.17, z)
                .with_scale(Vec3::splat(scale))
                .with_rotation(Quat::from_rotation_y(i as f32 * 2.4)),
        ));
    }
    for i in 0..42 {
        let z = 219. - (i as f32 * 1.47);
        let x = (i as f32 * 54.56).sin() * 35.;
        let y = height(x, z);
        if y < 1.2 {
            continue;
        }
        let path = if i == 12 {
            "rocks/fir_sapling/fir_sapling.gltf#Scene0"
        } else {
            "rocks/fern_02/fern_02.gltf#Scene0"
        };
        c.spawn((
            SceneRoot(assets.load(path)),
            Transform::from_xyz(x, y - 0.06, z)
                .with_rotation(Quat::from_rotation_y(i as f32))
                .with_scale(Vec3::splat(1.4)),
        ));
    }
}
