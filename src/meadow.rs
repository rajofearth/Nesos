use crate::world::{height, noise, river};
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
    strength: f32,
}
impl MaterialExtension for Wind {
    fn vertex_shader() -> ShaderRef {
        "grass.wgsl".into()
    }
}
pub type Grass = ExtendedMaterial<StandardMaterial, Wind>;

pub fn sky(
    c: &mut Commands,
    m: &mut Assets<Mesh>,
    a: &mut Assets<StandardMaterial>,
    assets: &AssetServer,
) {
    let mut dome = Sphere::new(450.).mesh().uv(192, 96);
    let xyz = dome
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let uv: Vec<[f32; 2]> = xyz
        .iter()
        .map(|p| {
            [
                0.5 + p[0].atan2(-p[2]) / std::f32::consts::TAU,
                0.49 - (p[1] / 450.).clamp(-1., 1.).asin() / std::f32::consts::PI,
            ]
        })
        .collect();
    dome.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    c.spawn((
        Name::new("Pine horizon"),
        Mesh3d(m.add(dome)),
        MeshMaterial3d(a.add(StandardMaterial {
            base_color_texture: Some(assets.load("mist.png")),
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            ..default()
        })),
        NotShadowCaster,
    ));
}

pub fn plant(mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<Grass>>) {
    let mat = mats.add(ExtendedMaterial {
        base: StandardMaterial {
            cull_mode: None,
            perceptual_roughness: 1.,
            reflectance: 0.08,
            ..default()
        },
        extension: Wind { strength: 1. },
    });
    let mut seed = 71932u32;
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.
    };
    for tile in 0..100 {
        let mut pos = vec![];
        let mut normals = vec![];
        let mut colors = vec![];
        let mut indices = vec![];
        let mut uv = vec![];
        let mut count = 0;
        for _ in 0..2300 {
            let x = ((tile % 10) as f32 + rand()) * 5. - 25.;
            let z = ((tile / 10) as f32 + rand()) * 5. - 25.;
            let y = height(x, z);
            let dist = (x - river(z)).abs();
            if y < 0.045 || dist > 13. || y > 2.6 {
                continue;
            }
            let patch = noise(x * 0.76, z * 0.76);
            if rand() > 0.72 + patch * 0.6 || (y < 0.17 && rand() > 0.24) {
                continue;
            }
            let dry = (0.37 + noise(x * 0.46, z * 0.46) * 0.53 + rand() * 0.28).clamp(0., 1.);
            let h = (0.23 + 0.14 * patch + rand() * 0.18) * if y < 0.28 { 1.65 } else { 1. };
            let hue = Vec3::new(0.12, 0.235, 0.038).lerp(Vec3::new(0.51, 0.425, 0.15), dry * dry);
            for blade in 0..6 {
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
                        0.15 + rand() * 0.68
                    };
                let w = if seed_head {
                    0.002
                } else {
                    0.002 + rand() * 0.0048
                };
                let first = pos.len() as u32;
                for (k, t) in [0.0f32, 0.46, 0.79, 1.].into_iter().enumerate() {
                    let p = root + Vec3::Y * length * (t - 0.17 * t * t) + dir * lean * t * t;
                    let n = (Vec3::Y + dir * (0.28 + t * 0.45)).normalize();
                    let tint = hue * (0.12 + 0.95 * t) + Vec3::new(0.08, 0.068, 0.018) * t.powi(4);
                    for sign in [-1., 1.] {
                        pos.push((p + side * w * sign * (1. - t * t)).to_array());
                        normals.push(n.to_array());
                        colors.push(tint.extend(1.).to_array());
                        uv.push([t, length]);
                    }
                    if k > 0 {
                        let a = first + (k as u32 - 1) * 2;
                        indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
                    }
                }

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
                        for pt in [start - side * 0.003, start + side * 0.003, end] {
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

        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(indices));
        c.spawn((
            Name::new(format!("Meadow {tile} / {count} blades")),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(mat.clone()),
            NotShadowCaster,
        ));
    }
}
