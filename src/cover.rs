use crate::{
    Player,
    stream::Blades,
    world::{height, noise},
};
use bevy::{
    asset::RenderAssetUsages, camera::visibility::RenderLayers, light::NotShadowCaster,
    mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use std::collections::HashMap;

const CELL: f32 = 8.;
#[derive(Default)]
pub struct Cover {
    cells: HashMap<IVec2, Vec<Entity>>,
    center: Option<IVec2>,
    queue: Vec<IVec2>,
}

// Generate one small patch per frame. Seed by world cell so a return trip is identical.
pub fn update(
    mut cover: Local<Cover>,
    player: Single<&Transform, With<Player>>,
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mat: Res<Blades>,
    assets: Res<AssetServer>,
) {
    let center = (player.translation.xz() / CELL).floor().as_ivec2();
    if cover.center != Some(center) {
        cover.center = Some(center);
        cover.cells.retain(|k, ids| {
            if (*k - center).abs().max_element() <= 2 {
                return true;
            }
            for id in ids {
                c.entity(*id).despawn();
            }
            false
        });
        cover.queue.clear();
        for x in -2..=2 {
            for z in -2..=2 {
                let k = center + IVec2::new(x, z);
                if !cover.cells.contains_key(&k) {
                    cover.queue.push(k)
                }
            }
        }
        cover.queue.sort_by_key(|k| -(center - *k).length_squared());
    }
    let Some(k) = cover.queue.pop() else { return };
    let mut ids = vec![];
    let mut state = crate::stream::seed(k) ^ 0xfacade;
    let mut r = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 40) as f32 / 16777216.
    };
    let o = k.as_vec2() * CELL;
    let mut pos = vec![];
    let mut uv = vec![];
    let mut colors = vec![];
    let mut idx = vec![];
    let mut normals = Vec::new();
    let mut ribbon =
        |p: Vec3, d: Vec3, w: f32, h: f32, bend: f32, color: Vec3, top: f32, stem: f32| {
            let side = Vec3::new(-d.z, 0., d.x) * w;
            let i = pos.len() as u32;
            for (t, width, light) in [(0., 1., 0.23), (0.58, 0.78, 0.86), (1., top, 1.34)] {
                // Cubic control points keep the root upright and turn the tip outward.
                let u = 1. - t;
                let rise = 1.2 * u * u * t + 2.58 * u * t * t + t * t * t;
                let lean = 1.05 * u * t * t + t * t * t;
                let pt = p + Vec3::Y * h * rise + d * bend * lean;
                for s in [-1., 1.] {
                    pos.push((pt + side * width * s).to_array());
                    normals.push(
                        (Vec3::Y + d * (0.48 + t * 0.38) + side.normalize_or_zero() * s * 0.32)
                            .normalize()
                            .to_array(),
                    );
                    // Petals inherit the bending weight at the stem tip.
                    uv.push(if stem > 0. { [1., stem] } else { [t, -s * h] });
                    colors.push((color * light).extend(1.).to_array());
                }
            }
            idx.extend([
                i,
                i + 1,
                i + 2,
                i + 2,
                i + 1,
                i + 3,
                i + 2,
                i + 3,
                i + 4,
                i + 4,
                i + 3,
                i + 5,
            ]);
        };
    // Jitter within a grid so a whole stretch cannot miss the random samples.
    for cell in 0..34 * 34 {
        let jitter = Vec2::new(r(), r()) * 0.8 + Vec2::splat(0.1);
        let Vec2 { x, y: z } =
            o + (Vec2::new((cell % 34) as f32, (cell / 34) as f32) + jitter) * (CELL / 34.);
        let y = height(x, z);
        let patch = noise(x * 0.36, z * 0.36) * 0.58
            + noise(x * 1.7, z * 1.7) * 0.32
            + 0.25 * (0.4 - crate::world::dryness(x, z, y));
        let bank = y < 0.48;
        let home = x.abs().max(z.abs()) < crate::stream::SIZE;
        if y < -0.045
            || r()
                > if bank {
                    1.0
                } else if home {
                    (0.68 + patch * 0.39).max(0.48)
                } else {
                    (0.88 + patch * 0.48).max(0.65)
                }
        {
            continue;
        }
        let root = Vec3::new(x, y - 0.047, z);
        let tint = crate::world::grass_color(crate::world::dryness(x, z, y));
        let len = if bank {
            0.47 + r() * 0.52
        } else {
            0.21 + r() * 0.26 + patch * 0.19
        };
        let flower = !bank && noise(x * 0.28 + 60., z * 0.28) > 0.04 && r() < 0.24;
        for _ in 0..6 {
            let d = Vec3::new(1., 0., 0.);
            let d = Quat::from_rotation_y(r() * 6.283185) * d;
            ribbon(
                root + d * r() * 0.12,
                d,
                if bank {
                    0.009 + r() * 0.008
                } else {
                    0.006 + r() * 0.006
                },
                len * (0.55 + r() * 0.56),
                len * r() * 0.72,
                tint * (0.66 + r() * 0.49),
                0.,
                0.,
            );
        }
        if flower {
            let h = len + 0.23;
            let petal = if patch > 0. {
                Vec3::new(0.94, 0.58, 0.08)
            } else {
                Vec3::new(0.78, 0.69, 0.58)
            };
            ribbon(root, Vec3::X, 0.006, h, 0., tint, 0.6, 0.);
            for i in 0..5 {
                let d = Quat::from_rotation_y(i as f32 * 1.256637) * Vec3::X;
                ribbon(root + Vec3::Y * h, d, 0.016, 0.019, 0.044, petal, 0.5, h);
            }
        }
    }
    if !pos.is_empty() {
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx));
        ids.push(
            c.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(mat.0.clone()),
                NotShadowCaster,
                RenderLayers::layer(1),
            ))
            .id(),
        );
    }
    // Anchor cobble bars to the channel, independent of the upland scatter.
    for j in 0..10 {
        let z = o.y + r() * CELL;
        let side = if j % 2 == 0 { 1. } else { -1. };
        let x = crate::world::river(z) + side * (3.52 + r() * 0.75);
        if x < o.x || x >= o.x + CELL || z.abs() < 29. {
            continue;
        }
        let s = 0.12 + r().powi(3) * 0.65;
        ids.push(
            c.spawn((
                crate::avatar::Prop { fern: false },
                SceneRoot(assets.load(crate::world::stone(x, z, false))),
                Transform::from_xyz(x, height(x, z) - s * crate::world::burial(), z)
                    .with_rotation(Quat::from_rotation_y(r() * 6.28))
                    .with_scale(Vec3::new(s * 1.4, s * 0.78, s)),
            ))
            .id(),
        );
    }
    for _ in 0..5 {
        let a = o + Vec2::new(r(), r()) * CELL;
        if a.abs().max_element() < 29. || height(a.x, a.y) < 0.03 {
            continue;
        }
        let scale = 0.32 + r().powi(3) * 1.25;
        for j in 0..4 {
            let p = a + Vec2::from_angle(r() * 6.283185) * scale * j as f32 * 0.56;
            let h = height(p.x, p.y);
            if h < 0. {
                continue;
            }
            let fern = j == 3 && h > 0.35;
            let s = if fern {
                0.64 + r() * 0.48
            } else {
                scale / (1. + j as f32)
            };
            let path = if fern {
                crate::world::fern(p.x, p.y)
            } else {
                crate::world::stone(p.x, p.y, false)
            };
            ids.push(
                c.spawn((
                    crate::avatar::Prop { fern },
                    SceneRoot(assets.load(path)),
                    Transform::from_xyz(
                        p.x,
                        h - if fern {
                            0.04
                        } else {
                            s * crate::world::burial()
                        },
                        p.y,
                    )
                    .with_rotation(Quat::from_rotation_y(r() * 6.283185))
                    .with_scale(Vec3::splat(s)),
                ))
                .id(),
            );
        }
    }
    cover.cells.insert(k, ids);
}
