use crate::world::{height, noise};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::Indices,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, PrimitiveTopology},
    shader::ShaderRef,
};
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Wind {
    #[uniform(100)]
    pub strength: f32,
    #[uniform(102)]
    pub weather: Vec4,
    #[uniform(101)]
    pub contact: Vec2,
}
impl MaterialExtension for Wind {
    fn vertex_shader() -> ShaderRef {
        "grass.wgsl".into()
    }
}
pub type Grass = ExtendedMaterial<StandardMaterial, Wind>;

pub fn plant(mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<Grass>>) {
    let mat = mats.add(ExtendedMaterial {
        base: StandardMaterial {
            cull_mode: None,
            perceptual_roughness: 1.,
            reflectance: 0.08,
            ..default()
        },
        extension: Wind {
            contact: Vec2::ZERO,
            weather: Vec4::ZERO,
            strength: 1.,
        },
    });
    c.insert_resource(crate::stream::Blades(mat.clone()));
    let mut seed = 71932u32;
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.
    };
    let span = crate::stream::SIZE / 5.;
    for tile in 0..100 {
        let mut pos = vec![];
        let mut normals = vec![];
        let mut colors = vec![];
        let mut indices = vec![];
        let mut uv = vec![];
        let mut count = 0;
        let mut distant = Vec::new();
        for _ in 0..1800 {
            let x = ((tile % 10) as f32 + rand()) * span - crate::stream::SIZE;
            let z = ((tile / 10) as f32 + rand()) * span - crate::stream::SIZE;
            let y = height(x, z);
            let edge = ((x.abs() - 7. + noise(x * 0.18, z * 0.18) * 3.) / 11.).clamp(0., 1.);
            let density =
                1. - edge * edge * (3. - 2. * edge) * (0.43 - 0.24 * noise(x * 0.35, z * 0.35));
            if y < 0.045 || (edge > 0. && rand() > density) {
                continue;
            }
            let patch = noise(x * 0.76, z * 0.76);
            if rand() > 0.78 + patch * 0.48 || (y < 0.17 && rand() > 0.24) {
                continue;
            }
            let dry = crate::world::dryness(x, z, y);
            let reeds = 1. + 0.65 * ((0.36 - y) / 0.18).clamp(0., 1.);
            let h = (0.23 + 0.12 * patch + rand() * 0.2) * reeds;
            let hue = crate::world::grass_color(dry) * (0.84 + rand() * 0.35);
            for blade in 0..4 {
                let angle = rand() * 6.283185;
                let dir = Vec3::new(angle.sin(), 0., angle.cos());
                let side = Vec3::new(dir.z, 0., -dir.x);
                let root = Vec3::new(x, y - 0.025, z) + dir * rand() * 0.08;
                let seed_head = blade == 0 && rand() < 0.12 + 0.22 * patch;
                let length = if seed_head {
                    h * 1.58
                } else {
                    h * (0.52 + rand() * 0.72)
                };
                let lean = length
                    * if seed_head {
                        0.21
                    } else {
                        0.28 + rand() * 0.85
                    };
                let w = if seed_head {
                    0.005
                } else {
                    0.008 + rand() * 0.007
                };
                let first = pos.len() as u32;
                for (k, t) in [0.0f32, 0.46, 0.79, 1.].into_iter().enumerate() {
                    let p = root + Vec3::Y * length * (t - 0.17 * t * t) + dir * lean * t * t;
                    let n = (Vec3::Y + dir * (0.28 + t * 0.45)).normalize();
                    let tint = hue * (0.12 + 0.95 * t) + Vec3::new(0.019, 0.022, 0.009) * t.powi(4);
                    for sign in [-1., 1.] {
                        pos.push((p + side * w * sign * (1. - t * t)).to_array());
                        normals.push(n.to_array());
                        colors.push(tint.extend(1.).to_array());
                        // Sign encodes the blade edge for view-dependent widening.
                        uv.push([t, length * sign]);
                    }
                    if k > 0 {
                        let a = first + (k as u32 - 1) * 2;
                        indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
                    }
                }

                // Far ribbons retain root width and bend but skip the middle rings and seeds.
                distant.extend([first, first + 1, first + 7]);
                count += 1;
                if seed_head {
                    let tip = root + Vec3::Y * length * 0.83 + dir * lean;
                    for n in 0..12 {
                        let angle = n as f32 * 2.4;
                        let facing = Vec3::new(angle.sin(), 0., angle.cos());
                        let start = tip + (Vec3::Y + dir * 0.52) * (n as f32 * 0.006);
                        let end = start
                            + facing * (0.018 - n as f32 * 0.0012)
                            + Vec3::Y * 0.026
                            + dir * 0.012;
                        let k = pos.len() as u32;
                        for pt in [start - side * 0.006, start + side * 0.006, end] {
                            pos.push(pt.to_array());
                            normals.push([0., 1., 0.]);
                            colors.push([0.58, 0.405, 0.14, 1.]);
                            uv.push([1., length]);
                        }
                        indices.extend([k, k + 1, k + 2]);
                    }
                }
            }
        }
        if pos.is_empty() {
            continue;
        }

        // Both levels use the same local origin for distance tests.
        let center = Vec3::new(
            (tile % 10) as f32 * span - 4.5 * span,
            0.,
            (tile / 10) as f32 * span - 4.5 * span,
        );
        let center = center.with_y(height(center.x, center.z));
        for p in &mut pos {
            *p = (Vec3::from_array(*p) - center).to_array();
        }
        let mut far_pos = vec![];
        let mut far_normals = vec![];
        let mut far_colors = vec![];
        let mut far_uv = vec![];
        for index in distant {
            let j = index as usize;
            let mut pt = Vec3::from(pos[j]);
            if uv[j][0] == 0. {
                let mid = Vec3::from(pos[if uv[j][1] < 0. { j + 1 } else { j - 1 }]);
                pt += (pt - mid) * 0.85;
            }
            far_pos.push(pt.to_array());
            far_normals.push(normals[j]);
            far_colors.push(colors[j]);
            far_uv.push(uv[j]);
        }
        let far = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, far_pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, far_normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, far_colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, far_uv);
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(indices));
        for (mesh, start, end) in [(mesh, 0., 12.), (far, 12., 66.)] {
            c.spawn((
                Name::new(format!("Meadow {tile} / {count} blades")),
                Transform::from_translation(center),
                bevy::camera::visibility::VisibilityRange {
                    start_margin: start..start,
                    end_margin: end..end,
                    use_aabb: false,
                },
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(mat.clone()),
                bevy::camera::visibility::RenderLayers::layer(1),
                NotShadowCaster,
            ));
        }
    }
    // The four permanent tiles are skipped by the streaming queue.
    for x in -1..=0 {
        for z in -1..=0 {
            let origin = Vec2::new(x as f32, z as f32) * crate::stream::SIZE;
            c.spawn((
                Name::new("Meadow tussocks"),
                Mesh3d(meshes.add(crate::stream::tussocks(origin, &mut rand))),
                MeshMaterial3d(mat.clone()),
                bevy::camera::visibility::RenderLayers::layer(1),
                NotShadowCaster,
            ));
        }
    }
}
