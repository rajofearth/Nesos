use crate::{
    Player,
    stream::Blades,
    world::{height, noise},
};
use bevy::{
    asset::RenderAssetUsages, camera::visibility::RenderLayers, mesh::Indices, prelude::*,
    render::render_resource::PrimitiveTopology,
};
use std::collections::HashMap;

const CELL: f32 = 8.;

fn smoothstep(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// Wet margin covers fully; upland eases from a layered home meadow to a floor
// that keeps dry hills planted without a square spawn boundary or bank contour.
fn cover_patch(x: f32, z: f32, dry: f32) -> f32 {
    noise(x * 0.28, z * 0.28) * 0.36 + noise(x * 1.15, z * 1.15) * 0.18 + (0.48 - dry) * 0.10
}

fn cover_weight(x: f32, z: f32, y: f32, patch: f32) -> f32 {
    let shore = 1. - smoothstep(0.12, 0.85, y);
    let home = 1. - smoothstep(16., 40., x.abs().max(z.abs()));
    let upland = (0.93 - 0.14 * home + patch * 0.18).clamp(0.82, 0.98);
    upland + (1. - upland) * shore
}

fn blade_size(y: f32, t: f32, dry: f32, patch: f32) -> (f32, f32, f32) {
    let shore = 1. - smoothstep(0.12, 0.85, y);
    let width = 0.0075 + 0.002 * shore;
    let spread = 0.006 + 0.002 * shore;
    let upland = 0.24 + t * 0.28 + dry * 0.09 + patch * 0.12;
    let bank = 0.47 + t * 0.52;
    (width, spread, upland * (1. - shore) + bank * shore)
}

fn bank_sedge_chance(y: f32) -> f32 {
    if !(-0.65..0.18).contains(&y) {
        return 0.;
    }
    0.33 * (1. - smoothstep(0.02, 0.18, y))
}

fn bank_grass_gate(y: f32) -> f32 {
    smoothstep(-0.04, 0.14, y)
}

fn flower_chance(x: f32, z: f32, y: f32, patch: f32) -> f32 {
    if y <= 0.42 {
        return 0.;
    }
    let altitude = smoothstep(0.42, 0.72, y);
    let cluster = smoothstep(0.16, 0.54, noise(x * 0.39 + 60., z * 0.39));
    altitude * cluster * (0.14 + 0.09 * patch).max(0.)
}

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
        let dry = crate::world::dryness(x, z, y);
        let patch = cover_patch(x, z, dry);
        let sedge = bank_sedge_chance(y);
        if sedge > 0. && noise(x * 1.1, z * 1.1) > 0.06 && r() < sedge {
            // Loose stands of dark ribbon weed and upright sedge, rooted in the bed.
            let emergent = y > -0.19;
            let root = Vec3::new(x, y - 0.035, z);
            for _ in 0..5 {
                let d = Vec2::from_angle(r() * 6.283185).extend(0.).xzy();
                let h = if emergent {
                    0.46 + r() * 0.47
                } else {
                    (-y) * r() * 0.87
                };
                ribbon(
                    root + d * 0.09,
                    d,
                    0.009 + r() * 0.011,
                    h,
                    h * 0.24,
                    Vec3::new(0.045, 0.102, 0.043),
                    0.04,
                    0.,
                );
            }
            continue;
        }
        let weight = cover_weight(x, z, y, patch) * bank_grass_gate(y);
        if weight <= 0. || r() > weight {
            continue;
        }
        let root = Vec3::new(x, y - 0.047, z);
        let tint = crate::world::grass_color(dry);
        let (width, spread, len) = blade_size(y, r(), dry, patch);
        let flower = r() < flower_chance(x, z, y, patch);
        for _ in 0..6 {
            let d = Vec3::new(1., 0., 0.);
            let d = Quat::from_rotation_y(r() * 6.283185) * d;
            ribbon(
                root + d * r() * 0.12,
                d,
                width + r() * spread,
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
                Vec3::new(0.38, 0.19, 0.68)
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
                RenderLayers::layer(1),
            ))
            .id(),
        );
    }
    // Anchor cobble bars to the channel, independent of the upland scatter.
    for j in 0..10 {
        let z = o.y + r() * CELL;
        let side = if j % 2 == 0 { 1. } else { -1. };
        let x = crate::world::river(z) + side * (1.15 + r() * 2.72);
        if x < o.x || x >= o.x + CELL || height(x, z) < -0.68 {
            continue;
        }
        let s = 0.09 + r().powi(3) * 0.46;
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
    let mut placed: Vec<Vec2> = vec![];
    for _ in 0..8 {
        let a = o + Vec2::new(r(), r()) * CELL;
        let river_dx = (a.x - crate::world::river(a.y)).abs();
        // Keep the spawn clearing uncluttered while populating banks and outer hillsides.
        if river_dx < 2.8
            || a.abs().max_element() < 16. + r() * 8.
            || height(a.x, a.y) < 0.03
            || placed.iter().any(|&q| q.distance_squared(a) < 1.8 * 1.8)
        {
            continue;
        }
        placed.push(a);
        let moist = noise(a.x * 0.17 + 13., a.y * 0.17) > -0.08;
        let scale = 0.34 + r().powi(3) * 1.25;
        for j in 0..4 {
            let p = a + Vec2::from_angle(r() * 6.283185) * scale * j as f32 * 0.56;
            let h = height(p.x, p.y);
            if h < 0. {
                continue;
            }
            let fern = (j >= 2 && moist && h > 0.14) || (j == 3 && h > 0.28);
            let s = if fern {
                0.68 + r() * 0.52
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bank_richness_fades_without_a_contour() {
        let (x, z) = (40., 10.);
        let dry = crate::world::dryness(x, z, 0.);
        let patch = cover_patch(x, z, dry);
        assert_eq!(cover_weight(x, z, 0., patch), 1.);
        let mut prev = 1.;
        for i in 1..=60 {
            let y = i as f32 * 0.02;
            let dry = crate::world::dryness(x, z, y);
            let w = cover_weight(x, z, y, cover_patch(x, z, dry));
            assert!((w - prev).abs() < 0.02, "shore jump at y={y}");
            prev = w;
        }
        assert!(prev <= 0.981);
        let (w0, s0, l0) = blade_size(0., 0.5, 0.3, 0.);
        let (w1, s1, l1) = blade_size(2., 0.5, 0.3, 0.);
        let (_, _, mid) = blade_size(0.485, 0.5, 0.3, 0.);
        assert!(w0 > w1 && s0 > s1 && l0 > mid && mid > l1);
    }

    #[test]
    fn no_density_step_at_spawn_boundary() {
        let mut prev: Option<f32> = None;
        for i in 0..=80 {
            let x = 26. + i as f32 * 0.05;
            let z = 10.;
            let y = height(x, z);
            let dry = crate::world::dryness(x, z, y);
            let w = cover_weight(x, z, y, cover_patch(x, z, dry));
            if let Some(p) = prev {
                assert!((w - p).abs() < 0.05, "density jump at x={x}");
            }
            prev = Some(w);
        }
    }

    #[test]
    fn distant_hills_stay_planted() {
        let mut sum = 0.;
        let mut n = 0;
        for x in (30..120).step_by(9) {
            for z in (-120..120).step_by(15) {
                let (x, z) = (x as f32, z as f32);
                let y = height(x, z);
                if y < 0.9 {
                    continue;
                }
                let dry = crate::world::dryness(x, z, y);
                let w = cover_weight(x, z, y, cover_patch(x, z, dry));
                assert!((0.74..=0.981).contains(&w), "weight {w} at ({x},{z})");
                sum += w;
                n += 1;
            }
        }
        assert!(n > 50);
        assert!(sum / n as f32 > 0.88);
    }

    #[test]
    fn riverbank_sedge_and_grass_blend_smoothly() {
        let mut prev_sedge = bank_sedge_chance(-0.2);
        let mut prev_grass = bank_grass_gate(-0.2);
        for i in 1..=50 {
            let y = -0.2 + i as f32 * 0.01;
            let sedge = bank_sedge_chance(y);
            let grass = bank_grass_gate(y);
            assert!((sedge - prev_sedge).abs() < 0.05, "sedge jump at y={y}");
            assert!((grass - prev_grass).abs() < 0.12, "grass jump at y={y}");
            prev_sedge = sedge;
            prev_grass = grass;
        }
        assert!(bank_sedge_chance(0.0) > 0.3);
        assert_eq!(bank_sedge_chance(0.2), 0.);
        assert_eq!(bank_grass_gate(-0.05), 0.);
        assert_eq!(bank_grass_gate(0.15), 1.);
    }

    #[test]
    fn flower_chance_feathers_without_cliff() {
        let mut prev = flower_chance(10., 10., 0.40, 0.2);
        for i in 1..=40 {
            let y = 0.40 + i as f32 * 0.01;
            let f = flower_chance(10., 10., y, 0.2);
            assert!((f - prev).abs() < 0.03, "flower jump at y={y}");
            prev = f;
        }
    }
}
