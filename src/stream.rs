use crate::{
    Player, Session, Trunks, forest,
    meadow::Grass,
    world::{height, noise, texture},
};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::Indices,
    prelude::*,
    render::{render_resource::PrimitiveTopology, view::ColorGrading},
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future},
};
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use std::{
    collections::{HashMap, HashSet},
    io::Write,
};
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Soil {
    #[texture(106)]
    #[sampler(107)]
    pub clouds: Handle<Image>,
    #[uniform(108)]
    pub sky_state: Vec4,
    #[texture(100)]
    #[sampler(101)]
    pub(crate) gravel: Handle<Image>,
    #[texture(102)]
    pub(crate) stone: Handle<Image>,
    #[texture(103)]
    pub(crate) litter: Handle<Image>,
    #[texture(104)]
    pub(crate) moss: Handle<Image>,
    #[texture(105)]
    pub(crate) turf: Handle<Image>,
}
impl MaterialExtension for Soil {
    fn fragment_shader() -> ShaderRef {
        "soil.wgsl".into()
    }
}
pub type Terrain = ExtendedMaterial<StandardMaterial, Soil>;
pub const SIZE: f32 = 28.8;
const SEED: u64 = 710239;
#[derive(Component)]
pub struct Follow;
#[derive(Resource)]
pub struct Pines(pub Vec<Handle<Grass>>);
#[derive(Resource)]
pub struct Blades(pub Handle<Grass>);
struct Tile {
    blades: Mesh,
    scrub: Mesh,
    ground: Mesh,
    trees: Vec<(usize, Mesh)>,
    spots: Vec<(f32, f32)>,
}
struct Loaded {
    entities: Vec<Entity>,
    spots: Vec<(f32, f32)>,
}
#[derive(Resource)]
pub struct Map {
    active: HashMap<IVec2, Loaded>,
    jobs: HashMap<IVec2, Task<Tile>>,
    visited: HashSet<IVec2>,
    material: Handle<Terrain>,
    center: IVec2,
    home: usize,
    queue: Vec<IVec2>,
    journal: Option<std::fs::File>,
}
impl Map {
    pub fn status(&self) -> String {
        format!(
            "Seed {SEED}    tiles {}    explored {}    workers {}",
            self.active.len(),
            self.visited.len(),
            self.jobs.len()
        )
    }
}
pub fn grade() -> ColorGrading {
    let mut g = ColorGrading::default();
    g.global.post_saturation = 1.14;
    g.shadows.saturation = 0.89;
    g.midtones.contrast = 1.025;
    g.highlights.gain = 1.035;
    g
}
pub fn init(
    lighting: Res<crate::rendering::Lighting>,
    weather: Res<crate::weather::Weather>,
    mut c: Commands,
    mut mats: ResMut<Assets<Terrain>>,
    assets: Res<AssetServer>,
    session: Res<Session>,
) {
    let path = format!("world-{SEED}.txt");
    let visited = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (x, z) = l.split_once(' ')?;
            Some(IVec2::new(x.parse().ok()?, z.parse().ok()?))
        })
        .collect();
    let journal = if session.smoke {
        None
    } else {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()
    };
    c.insert_resource(Map {
        visited,
        journal,
        active: default(),
        jobs: default(),
        queue: vec![],
        home: 0,
        center: IVec2::splat(-999),
        material: mats.add(Terrain {
            base: {
                let mut mat = StandardMaterial {
                    base_color_texture: Some(texture(&assets, "forest_ground_04.png")),
                    perceptual_roughness: 0.96,
                    ..default()
                };
                lighting.ground.apply(&mut mat);
                mat
            },
            extension: Soil {
                clouds: weather.map.clone(),
                sky_state: Vec4::ZERO,
                gravel: texture(&assets, "coast_sand_rocks_02.png"),
                stone: texture(&assets, "rocky_terrain_02.png"),
                litter: texture(&assets, "forest_leaves_03.png"),
                moss: texture(&assets, "mossy_rock.png"),
                turf: texture(&assets, "grass_ground.png"),
            },
        }),
    });
}
pub(crate) fn seed(k: IVec2) -> u64 {
    SEED ^ (k.x as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ (k.y as u64).wrapping_mul(0x94d049bb133111eb)
}
pub fn tussocks(o: Vec2, mut rand: impl FnMut() -> f32) -> Mesh {
    // Persistent tussocks keep a broken silhouette where individual blades disappear.
    // Each clump shares one root and uses five tapered blades, with no per-plant entity.
    let mut fans = Vec::new();
    let mut tones = Vec::new();
    let mut weights = Vec::new();
    for _ in 0..950 {
        let x = o.x + rand() * SIZE;
        let z = o.y + rand() * SIZE;
        let h = height(x, z);
        let patch = noise(x * 0.22, z * 0.22);
        if h < 0.09 || patch + rand() * 0.65 < 0.32 {
            continue;
        }
        let root = Vec3::new(x, h - 0.085, z);
        let color =
            crate::world::grass_color(crate::world::dryness(x, z, h)) * (0.58 + rand() * 0.5);
        let scale =
            (0.34 + rand() * 0.38 + patch * 0.18) * (1. - 0.48 * crate::world::openness(x, z));
        for i in 0..5 {
            let a = (i as f32 + rand() * 0.5) * 1.2566;
            let d = Vec3::new(a.sin(), 0., a.cos());
            let side = Vec3::new(-d.z, 0., d.x) * scale * 0.115;
            let tip =
                root + (d * (0.35 + 0.44 * rand()) + Vec3::Y * (0.45 + rand() * 0.53)) * scale;
            for (pt, t) in [(root - side, 0.), (root + side, 0.), (tip, 1.)] {
                fans.push(pt.to_array());
                tones.push((color * (0.27 + t)).extend(0.25).to_array());
                weights.push([t, scale]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0f32, 1., 0.]; fans.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, fans)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, tones)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, weights)
}
fn build(k: IVec2) -> Tile {
    let o = k.as_vec2() * SIZE;
    let mut pos = vec![];
    let mut normals = vec![];
    let mut uv = vec![];
    let mut colors = vec![];
    let mut indices = vec![];
    const N: u32 = 48;
    for j in 0..=N {
        for i in 0..=N {
            let p = o + Vec2::new(i as f32, j as f32) * (SIZE / N as f32);
            let (x, z) = (p.x, p.y);
            let h = height(x, z);
            pos.push([x, h, z]);
            normals.push(
                Vec3::new(
                    height(x - 0.3, z) - height(x + 0.3, z),
                    0.6,
                    height(x, z - 0.3) - height(x, z + 0.3),
                )
                .normalize()
                .to_array(),
            );
            uv.push([x / 3., z / 3.]);
            let v = 0.76 + noise(x * 0.16, z * 0.16) * 0.24;
            // Preserve the blade palette when the individual blades become subpixel.
            let dry = crate::world::dryness(x, z, h);
            let litter = (noise(x * 0.095, z * 0.095) * 0.75 + 0.42).clamp(0.05, 0.94);
            colors.push(if h < 0.27 {
                [v * 0.6, v * 0.54, v * 0.39, 1.]
            } else {
                [v * 0.59, v * 0.82, litter, dry]
            });
            if i < N && j < N {
                let a = j * (N + 1) + i;
                let b = a + N + 1;
                indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    // Skirts close sub-sample gaps where the finer meadow grid meets a tile.
    for side in 0..4 {
        let first = pos.len() as u32;
        for i in 0..=N {
            let n = match side {
                0 => i,
                1 => i * (N + 1) + N,
                2 => N * (N + 1) + N - i,
                _ => (N - i) * (N + 1),
            } as usize;
            for offset in [0., -0.6] {
                let mut p = pos[n];
                p[1] += offset;
                pos.push(p);
                normals.push(normals[n]);
                uv.push(uv[n]);
                colors.push(colors[n]);
            }
            if i > 0 {
                let a = first + 2 * i - 2;
                indices.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
            }
        }
    }
    let mut ground = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(indices));
    let _ = ground.generate_tangents();
    let mut state = seed(k);
    let mut rand = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 40) as f32 / 16777216.
    };
    let mut spots = vec![];
    // Sample irregular stands. Wet margins and steep faces support fewer trees.
    for _ in 0..56 {
        let x = o.x + rand() * SIZE;
        let z = o.y + rand() * SIZE;
        let h = height(x, z);
        if h < 0.43 {
            continue;
        }
        let grade = (height(x + 1., z) - h).hypot(height(x, z + 1.) - h);
        let grove = noise(x * 0.053, z * 0.053);
        let spacing = 3.0 - 0.85 * grove;
        let open = crate::world::openness(x, z);
        if grade < 0.85
            && rand() > open * 0.97
            && rand() < 0.62 + 0.35 * grove - 0.30 * grade
            && spots
                .iter()
                .all(|&(a, b): &(f32, f32)| (a - x).hypot(b - z) > spacing)
        {
            spots.push((x, z));
        }
    }
    let mut pos = vec![];
    let mut colors = vec![];
    let mut uv = vec![];
    let mut indices = vec![];
    // Jitter one clump per cell so random clusters cannot leave large holes.
    const CELLS: u32 = 73;
    for cell in 0..CELLS * CELLS {
        let x = o.x + ((cell % CELLS) as f32 + rand()) * (SIZE / CELLS as f32);
        let z = o.y + ((cell / CELLS) as f32 + rand()) * (SIZE / CELLS as f32);
        let h = height(x, z);
        let patch = noise(x * 0.36, z * 0.36);
        let shore = ((1.2 - h) / 0.95).clamp(0., 1.);
        if h < -0.04 || rand() > (0.83 + patch * 0.37).max(0.66 + 0.34 * shore) {
            continue;
        }
        let dry = crate::world::dryness(x, z, h);
        let tint = crate::world::grass_color(dry) * (0.79 + rand() * 0.42);
        // Spread the four blades around the root while varying their orientation.
        let rotation = rand() * std::f32::consts::TAU;
        for quadrant in 0..4 + (shore * 5.).round() as usize {
            let angle = rotation + (quadrant as f32 + rand() * 0.72) * std::f32::consts::FRAC_PI_2;
            let d = Vec3::new(angle.cos(), 0., angle.sin());
            let base = Vec3::new(x, h - 0.044, z) + d * (0.07 + rand() * 0.11);
            let w = Vec3::new(-d.z, 0., d.x) * 0.029;
            let len = 0.20 + rand() * 0.24 + patch * 0.065 + shore * (0.12 + rand() * 0.19);
            let i = pos.len() as u32;
            indices.extend([i, i + 1, i + 2]);
            for (pt, t) in [
                (base - w, 0.),
                (base + w, 0.),
                (base + (Vec3::Y + d * (0.47 + 0.68 * dry)) * len, 1.),
            ] {
                pos.push(pt.to_array());
                uv.push([t, len]);
                colors.push((tint * (0.18 + t)).extend(1.).to_array());
            }
        }
    }
    let scrub = tussocks(o, rand);
    let blades = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0f32, 1., 0.]; pos.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(indices));
    Tile {
        blades,
        scrub,
        ground,
        trees: forest::outer(&spots, seed(k)),
        spots,
    }
}
pub fn update(
    mut c: Commands,
    mut map: ResMut<Map>,
    mut session: ResMut<Session>,
    pines: Res<Pines>,
    blades: Res<Blades>,
    mut meshes: ResMut<Assets<Mesh>>,
    cam: Single<&Transform, With<Player>>,
    sun: Single<&DirectionalLight>,
    mut visibility: Query<&mut Visibility>,
    mut followers: Query<&mut Transform, (With<Follow>, Without<Player>)>,
    mut trunks: ResMut<Trunks>,
) {
    let p = cam.translation;
    let center = (p.xz() / SIZE).floor().as_ivec2();
    for mut t in &mut followers {
        t.translation.x = p.x;
        t.translation.z = p.z;
    }
    // Keep streamed state warm. Only skip tiles wholly beyond the beam and fog.
    for (k, tile) in &map.active {
        let delta =
            (p.xz() - (k.as_vec2() + Vec2::splat(0.5)) * SIZE).abs() - Vec2::splat(SIZE * 0.5);
        let hide = sun.illuminance < 400. && delta.max(Vec2::ZERO).length_squared() > 48. * 48.;
        let target = if hide {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        for &e in &tile.entities {
            if let Ok(mut v) = visibility.get_mut(e) {
                if *v != target {
                    *v = target;
                }
            }
        }
    }
    let mut changed = false;
    if map.center != center {
        if map.home == 0 {
            map.home = trunks.0.len();
        }
        map.center = center;
        if map.visited.insert(center) {
            if let Some(file) = map.journal.as_mut() {
                if let Err(e) = writeln!(file, "{} {}", center.x, center.y) {
                    warn!("{e}");
                }
            }
        }
        let near = |k: IVec2| (k - center).abs().max_element() <= 3;
        map.active.retain(|k, tile| {
            if near(*k) {
                return true;
            }
            let _ = writeln!(session.file, "unload {k:?}");
            for e in &tile.entities {
                c.entity(*e).despawn();
            }
            false
        });
        map.jobs.retain(|k, _| near(*k));
        map.queue.clear();
        for x in -3..=3 {
            for z in -3..=3 {
                let k = center + IVec2::new(x, z);
                if (-1..=0).contains(&k.x) && (-1..=0).contains(&k.y) {
                    continue;
                }
                if !map.active.contains_key(&k) && !map.jobs.contains_key(&k) {
                    map.queue.push(k);
                }
            }
        }
        map.queue.sort_by_key(|k| -(center - *k).length_squared());
        changed = true;
    }
    let ready = map
        .jobs
        .iter_mut()
        .find_map(|(k, t)| block_on(future::poll_once(t)).map(|tile| (*k, tile)));
    if let Some((k, tile)) = ready {
        map.jobs.remove(&k);
        let mut entities = vec![
            c.spawn((
                Name::new(format!("Ground {k:?}")),
                Mesh3d(meshes.add(tile.ground)),
                MeshMaterial3d(map.material.clone()),
            ))
            .id(),
        ];
        if tile.scrub.count_vertices() > 0 {
            entities.push(
                c.spawn((
                    Name::new("Slope tussocks"),
                    Mesh3d(meshes.add(tile.scrub)),
                    MeshMaterial3d(blades.0.clone()),
                    bevy::camera::visibility::RenderLayers::layer(1),
                    NotShadowCaster,
                ))
                .id(),
            );
        }
        if tile.blades.count_vertices() > 0 {
            entities.push(
                c.spawn((
                    Name::new(format!("Meadow {k:?}")),
                    Mesh3d(meshes.add(tile.blades)),
                    MeshMaterial3d(blades.0.clone()),
                    bevy::camera::visibility::RenderLayers::layer(1),
                    NotShadowCaster,
                    bevy::camera::visibility::VisibilityRange {
                        start_margin: 0.0..0.0,
                        end_margin: 65.0..65.0,
                        use_aabb: true,
                    },
                ))
                .id(),
            );
        }
        for (i, mut mesh) in tile.trees {
            let center = (k.as_vec2() + Vec2::splat(0.5)) * SIZE;
            let origin = Vec3::new(center.x, 0., center.y);
            mesh.translate_by(Vec3::new(-30., 0., -30.) - origin);
            if (1..4).contains(&i) {
                entities.push(forest::crown(
                    &mut c,
                    &mesh,
                    &mut meshes,
                    origin,
                    &pines.0[0],
                ));
            }
            let mut tree = c.spawn((
                Name::new(format!("Pines {k:?}")),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(pines.0[i].clone()),
                Transform::from_translation(origin),
            ));
            if i != 0 || cfg!(feature = "firstone") {
                use bevy::camera::visibility::VisibilityRange;
                tree.insert(if i == 4 {
                    VisibilityRange {
                        start_margin: 54.0..57.0,
                        end_margin: 150.0..150.0,
                        use_aabb: false,
                    }
                } else {
                    VisibilityRange {
                        start_margin: 0.0..0.0,
                        end_margin: 54.0..57.0,
                        use_aabb: false,
                    }
                });
            }
            if i != 0 {
                tree.insert(NotShadowCaster);
            }
            entities.push(tree.id());
        }
        let _ = writeln!(
            session.file,
            "load {k:?} seed={} entities={entities:?} trees={:?}",
            seed(k),
            tile.spots
        );
        map.active.insert(
            k,
            Loaded {
                entities,
                spots: tile.spots,
            },
        );
        changed = true;
    }
    while map.jobs.len() < 2 {
        let Some(k) = map.queue.pop() else { break };
        map.jobs.insert(
            k,
            AsyncComputeTaskPool::get().spawn(async move { build(k) }),
        );
    }
    if changed {
        trunks.0.truncate(map.home);
        for t in map.active.values() {
            trunks.0.extend_from_slice(&t.spots);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn revisit() {
        let a = build(IVec2::new(-5, 3));
        let b = build(IVec2::new(-5, 3));
        assert_eq!(a.spots, b.spots);
        #[cfg(not(feature = "firstone"))]
        {
            let trees = forest::outer(&[(40., 12.), (47., 15.)], 42);
            let near: usize = trees
                .iter()
                .filter(|(i, _)| (1..4).contains(i))
                .map(|(_, m)| m.count_vertices())
                .sum();
            let far = trees
                .iter()
                .find(|(i, _)| *i == 4)
                .unwrap()
                .1
                .count_vertices();
            assert!(far > 0 && far * 3 < near * 2);
            assert_eq!(far % 6, 0);
        }
        assert!(a.blades.count_vertices() > 0);
        assert!(a.scrub.count_vertices() > 0);
        let positions = |mesh: &Mesh| {
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .to_vec()
        };
        assert_eq!(positions(&a.scrub), positions(&b.scrub));
        assert_eq!(
            a.blades
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3(),
            b.blades
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
        );
        assert_eq!(
            a.ground
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3(),
            b.ground
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
        );
    }
    #[test]
    fn neighbors() {
        let a = build(IVec2::new(3, 1));
        let b = build(IVec2::new(4, 1));
        for j in 0..49 {
            let p = |m: &Mesh, i: usize| {
                Vec3::from_array(
                    m.attribute(Mesh::ATTRIBUTE_POSITION)
                        .unwrap()
                        .as_float3()
                        .unwrap()[i],
                )
            };
            assert!(p(&a.ground, j * 49 + 48).distance(p(&b.ground, j * 49)) < 0.001);
        }
    }
}
