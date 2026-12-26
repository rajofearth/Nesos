//! Procedural forest dressing: layered evergreens, root flares, meadow grass and mossy boulders.
//! Geometry is accumulated per world chunk and material, then uploaded as one mesh per bucket.

use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};

const WORLD_MIN: f32 = -30.0;
const WORLD_SIZE: f32 = 60.0;
const CHUNK_COUNT: usize = 6;
const CHUNK_SIZE: f32 = WORLD_SIZE / CHUNK_COUNT as f32;
const MAT_BARK: usize = 0;
#[cfg(not(feature = "firstone"))]
const MAT_NEEDLES_DEEP: usize = 1;
#[cfg(not(feature = "firstone"))]
const MAT_NEEDLES_MID: usize = 2;
#[cfg(not(feature = "firstone"))]
const MAT_NEEDLES_SUN: usize = 3;
const MAT_COUNT: usize = 4;

const MAT_NAMES: [&str; MAT_COUNT] = [
    "Forest bark",
    "Forest needles deep",
    "Forest needles mid",
    "Forest needles sun",
];

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    assets: &AssetServer,
    wind: &mut Assets<crate::meadow::Grass>,
    weather: &crate::weather::Weather,
    lighting: &crate::rendering::Lighting,
) -> usize {
    let mat_handles = build_materials(mats);
    for i in 1..=3 {
        let mat = mats.get_mut(&mat_handles[i]).unwrap();
        mat.base_color = Color::srgb(
            0.63 + i as f32 * 0.11,
            0.71 + i as f32 * 0.085,
            0.83 + i as f32 * 0.05,
        );
        mat.base_color_texture = Some(assets.load("bough.png"));
        #[cfg(feature = "firstone")]
        {
            mat.base_color_texture = Some(assets.load(
                [
                    "embedded://nesos/firstone/A.png",
                    "embedded://nesos/firstone/B.png",
                    "embedded://nesos/firstone/D.png",
                ][i - 1],
            ));
            mat.base_color = Color::srgb(0.65, 0.65, 0.66);
        }
        mat.alpha_mode = AlphaMode::Mask(0.44);
        mat.cull_mode = None;
        mat.double_sided = true;
        mat.reflectance = 0.04;
        mat.perceptual_roughness = 1.;
    }
    let bark = mats.get_mut(&mat_handles[0]).unwrap();
    bark.base_color = Color::srgb(0.64, 0.61, 0.57);
    lighting.bark.apply(bark);
    bark.reflectance = 0.035;
    bark.perceptual_roughness = 0.98;
    bark.base_color_texture = Some(crate::world::texture(assets, "bark_brown_02.png"));
    let mut batch = Batch::new();

    let tree_spots = plant_trees(&mut batch);
    let foliage = mat_handles
        .iter()
        .map(|h| {
            wind.add(crate::meadow::Grass {
                base: mats.get(h).unwrap().clone(),
                extension: crate::meadow::Wind {
                    clouds: weather.map.clone(),
                    sky_state: Vec4::ZERO,
                    contact: Vec4::ZERO,
                    weather: Vec4::ZERO,
                    strength: -1.,
                    trail: [Vec4::ZERO; 4],
                },
            })
        })
        .collect::<Vec<_>>();
    let mut variants = foliage.clone();
    if cfg!(feature = "firstone") {
        let mut far = mats.get(&mat_handles[1]).unwrap().clone();
        far.base_color_texture = Some(assets.load("embedded://nesos/firstone/distant.png"));
        far.base_color = Color::srgb(0.49, 0.46, 0.52);
        far.alpha_mode = AlphaMode::Mask(0.32);
        variants.push(wind.add(crate::meadow::Grass {
            base: far,
            extension: crate::meadow::Wind {
                clouds: weather.map.clone(),
                sky_state: Vec4::ZERO,
                contact: Vec4::ZERO,
                weather: Vec4::ZERO,
                strength: -1.,
                trail: [Vec4::ZERO; 4],
            },
        }));
    }
    if !cfg!(feature = "firstone") {
        variants.push(foliage[MAT_COUNT / 2].clone());
    }
    commands.insert_resource(crate::stream::Pines(variants));
    flush(commands, meshes, &foliage, batch);
    let count = tree_spots.len();
    commands.insert_resource(crate::Trunks(tree_spots));
    count
}

fn build_materials(mats: &mut Assets<StandardMaterial>) -> Vec<Handle<StandardMaterial>> {
    let make = |color: Color, roughness: f32, reflectance: f32| StandardMaterial {
        base_color: color,
        perceptual_roughness: roughness,
        metallic: 0.0,
        reflectance,
        ..default()
    };

    vec![
        mats.add(make(Color::srgb(0.27, 0.17, 0.10), 0.95, 0.22)),
        mats.add(make(Color::srgb(0.055, 0.17, 0.095), 0.90, 0.28)),
        mats.add(make(Color::srgb(0.095, 0.29, 0.125), 0.86, 0.30)),
        mats.add(make(Color::srgb(0.24, 0.43, 0.155), 0.82, 0.32)),
    ]
}

// ---------------------------------------------------------------------------
// Batched mesh accumulation
// ---------------------------------------------------------------------------

struct Batch {
    builders: Vec<Option<MeshBuilder>>,
}

impl Batch {
    fn new() -> Self {
        Self {
            builders: (0..CHUNK_COUNT * CHUNK_COUNT * MAT_COUNT)
                .map(|_| None)
                .collect(),
        }
    }

    fn chunk_of(x: f32, z: f32) -> usize {
        let max = (CHUNK_COUNT - 1) as f32;
        let cx = ((x - WORLD_MIN) / CHUNK_SIZE).floor().clamp(0.0, max) as usize;
        let cz = ((z - WORLD_MIN) / CHUNK_SIZE).floor().clamp(0.0, max) as usize;
        cz * CHUNK_COUNT + cx
    }

    fn get(&mut self, chunk: usize, mat: usize) -> &mut MeshBuilder {
        let idx = chunk * MAT_COUNT + mat;
        let cx = chunk % CHUNK_COUNT;
        let cz = chunk / CHUNK_COUNT;
        let ox = WORLD_MIN + cx as f32 * CHUNK_SIZE;
        let oz = WORLD_MIN + cz as f32 * CHUNK_SIZE;
        self.builders[idx].get_or_insert_with(|| MeshBuilder::new(ox, oz))
    }
}

struct MeshBuilder {
    ox: f32,
    oz: f32,
    wind: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    fn new(ox: f32, oz: f32) -> Self {
        Self {
            ox,
            oz,
            wind: vec![],
            uv: Vec::new(),
            positions: Vec::new(),
            normals: Vec::new(),
            indices: Vec::new(),
        }
    }

    #[inline]
    fn push(&mut self, p: Vec3, n: Vec3) {
        self.positions.push([p.x - self.ox, p.y, p.z - self.oz]);
        self.normals.push([n.x, n.y, n.z]);
        self.indices.push((self.positions.len() - 1) as u32);
    }

    #[inline]
    #[cfg(not(feature = "firstone"))]
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, n: Vec3) {
        self.push(a, n);
        self.push(b, n);
        self.push(c, n);
    }

    #[inline]
    #[cfg(not(feature = "firstone"))]
    fn tri_outward(&mut self, a: Vec3, b: Vec3, c: Vec3, interior: Vec3) -> Option<Vec3> {
        let (a, b, c, n) = orient_outward(a, b, c, interior)?;
        self.tri(a, b, c, n);
        Some(n)
    }

    fn into_mesh(self, mat: usize) -> Mesh {
        let uvs: Vec<[f32; 2]> = if !self.uv.is_empty() {
            self.uv
        } else {
            self.positions
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    if (1..=3).contains(&mat) {
                        [[0., 0.], [1., 0.], [0., 1.], [0., 1.], [1., 0.], [1., 1.]][i % 6]
                    } else {
                        [(p[0] + p[2]) * 0.58, p[1] * 0.31]
                    }
                })
                .collect()
        };
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_COLOR,
            if self.wind.is_empty() {
                vec![[1.0f32; 4]; self.positions.len()]
            } else {
                self.wind
            },
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(self.indices));
        if mat == MAT_BARK {
            let _ = mesh.generate_tangents();
        }
        mesh
    }
}

#[inline]
#[cfg(not(feature = "firstone"))]
fn orient_outward(a: Vec3, b: Vec3, c: Vec3, interior: Vec3) -> Option<(Vec3, Vec3, Vec3, Vec3)> {
    let n = (b - a).cross(c - a);
    let len = n.length();
    if len < 1.0e-7 {
        return None;
    }
    let n = n / len;
    let centroid = (a + b + c) / 3.0;
    if n.dot(centroid - interior) < 0.0 {
        Some((a, c, b, -n))
    } else {
        Some((a, b, c, n))
    }
}

fn flush(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mat_handles: &[Handle<crate::meadow::Grass>],
    batch: Batch,
) {
    for (idx, slot) in batch.builders.into_iter().enumerate() {
        let Some(builder) = slot else { continue };
        if builder.indices.is_empty() {
            continue;
        }
        let mat = idx % MAT_COUNT;
        let chunk = idx / MAT_COUNT;
        let ox = WORLD_MIN + (chunk % CHUNK_COUNT) as f32 * CHUNK_SIZE;
        let oz = WORLD_MIN + (chunk / CHUNK_COUNT) as f32 * CHUNK_SIZE;
        let raw = builder.into_mesh(mat);
        if mat != MAT_BARK {
            crown(
                commands,
                &raw,
                meshes,
                Vec3::new(ox, 0., oz),
                &mat_handles[0],
            );
        }
        let mesh = meshes.add(raw);
        let mut entity = commands.spawn((
            Name::new(MAT_NAMES[mat]),
            Mesh3d(mesh),
            MeshMaterial3d(mat_handles[mat].clone()),
            Transform::from_xyz(ox, 0.0, oz),
        ));
        if mat != MAT_BARK {
            entity.insert(bevy::light::NotShadowCaster);
        }
    }
}

// ---------------------------------------------------------------------------
// Deterministic noise and RNG
// ---------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / 16_777_216.0
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

fn plant_trees(batch: &mut Batch) -> Vec<(f32, f32)> {
    let mut rng = Rng::new(825711);
    let mut spots = Vec::new();
    for _ in 0..480 {
        let x = rng.range(-27., 27.);
        let z = rng.range(-27., 27.);
        if (x - crate::world::river(z)).abs() < rng.range(6., 11.)
            || (z > 6. && x > -11. && x < 6.)
            || spots
                .iter()
                .any(|&(a, b): &(f32, f32)| (a - x).hypot(b - z) < 2.24)
        {
            continue;
        }
        let y = crate::world::height(x, z);
        if y < 0.38
            || (crate::world::height(x + 1., z) - y).hypot(crate::world::height(x, z + 1.) - y)
                > 0.82
        {
            continue;
        }
        add_tree(batch, Batch::chunk_of(x, z), x, z, y, &mut rng);
        spots.push((x, z));
    }
    spots
}
#[cfg(not(feature = "firstone"))]
fn add_tree(batch: &mut Batch, chunk: usize, x: f32, z: f32, ground: f32, rng: &mut Rng) {
    let young = x.abs().max(z.abs()) > 28.8 && crate::world::noise(x * 0.41, z * 0.41) > 0.08;
    let total_h = if young {
        3.2 + 6. * rng.next_f32()
    } else {
        11.0 + 11.3 * rng.next_f32().powf(1.3)
    };
    let trunk_r = 0.10 + total_h * 0.0095;
    let base_y = ground - 0.25;
    let lean_x = rng.range(-0.032, 0.032) * total_h;
    let lean_z = rng.range(-0.032, 0.032) * total_h;
    let wobble_phase = rng.range(0.0, TAU);
    let wobble_amp = rng.range(0.05, 0.15);
    let wobble_freq = rng.range(0.32, 0.55);

    let bend = |y: f32| -> (f32, f32) {
        let t = ((y - base_y) / total_h).clamp(0.0, 1.0);
        let sway = (t * total_h * wobble_freq + wobble_phase).sin() * wobble_amp * t;
        (
            x + lean_x * t.powf(1.55) + sway,
            z + lean_z * t.powf(1.55) + sway * 0.55,
        )
    };

    // Tapered, gently bent trunk with a flared buried base.
    {
        let bark = batch.get(chunk, MAT_BARK);
        let sides = 11usize;
        let ring_offsets = [
            0.0,
            0.85,
            total_h * 0.28,
            total_h * 0.56,
            total_h * 0.80,
            total_h * 0.97,
        ];
        let radius_mul = [1.62, 1.02, 0.86, 0.66, 0.42, 0.10];
        let twist = rng.range(0.0, TAU);
        let mut rings: Vec<Vec<Vec3>> = Vec::with_capacity(ring_offsets.len());
        let mut centers: Vec<Vec3> = Vec::with_capacity(ring_offsets.len());

        for (k, (&off, &rm)) in ring_offsets.iter().zip(radius_mul.iter()).enumerate() {
            let y = base_y + off;
            let (cx, cz) = bend(y);
            centers.push(Vec3::new(cx, y, cz));
            let mut ring = Vec::with_capacity(sides);
            for i in 0..sides {
                let ang = twist
                    + i as f32 * TAU / sides as f32
                    + k as f32 * 0.09
                    + rng.range(-0.13, 0.13);
                let rad = trunk_r * rm * rng.range(0.88, 1.12);
                ring.push(Vec3::new(cx + ang.cos() * rad, y, cz + ang.sin() * rad));
            }
            rings.push(ring);
        }

        for k in 0..rings.len() - 1 {
            let mid = (centers[k] + centers[k + 1]) * 0.5;
            for i in 0..sides {
                let j = (i + 1) % sides;
                let a = rings[k][i];
                let b = rings[k][j];
                let c = rings[k + 1][j];
                let d = rings[k + 1][i];
                bark.tri_outward(a, b, c, mid);
                bark.tri_outward(a, c, d, mid);
            }
        }
    }

    // Root buttresses fanning out from the trunk flare.
    {
        let bark = batch.get(chunk, MAT_BARK);
        let root_count = 4 + (rng.next_f32() * 3.0) as usize;
        let start_ang = rng.range(0.0, TAU);
        for i in 0..root_count {
            let ang = start_ang + i as f32 * TAU / root_count as f32 + rng.range(-0.22, 0.22);
            let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
            let perp = Vec3::new(-dir.z, 0.0, dir.x);
            let len = trunk_r * rng.range(2.2, 3.3);
            let half_w = trunk_r * rng.range(0.30, 0.46);
            let top = Vec3::new(
                x + dir.x * trunk_r * 0.30,
                ground + 0.72,
                z + dir.z * trunk_r * 0.30,
            );
            let shoulder = Vec3::new(
                x + dir.x * trunk_r * 0.72,
                ground - 0.10,
                z + dir.z * trunk_r * 0.72,
            );
            let left = shoulder + perp * half_w;
            let right = shoulder - perp * half_w;
            let tip_x = x + dir.x * len;
            let tip_z = z + dir.z * len;
            let tip_ground = crate::world::height(tip_x, tip_z).min(ground);
            let tip = Vec3::new(tip_x, tip_ground - 0.22, tip_z);
            let interior = Vec3::new(
                x + dir.x * trunk_r * 0.55,
                ground + 0.05,
                z + dir.z * trunk_r * 0.55,
            );
            bark.tri_outward(top, left, tip, interior);
            bark.tri_outward(top, tip, right, interior);
            bark.tri_outward(left, right, tip, interior);
        }
    }

    let start = if young {
        rng.range(0.08, 0.24)
    } else {
        rng.range(0.16, 0.44) + if x < -10. && x > -30. { 0.08 } else { 0. }
    };
    // Vary crown outline without changing the seeded placement sequence.
    let form = crate::world::noise(x * 0.31, z * 0.31);
    let radius = total_h * rng.range(0.125, 0.21) * (1. + 0.15 * form);
    let phase = (x * 0.41 + z * 0.29).rem_euclid(TAU);
    for i in 0..105 {
        let t = i as f32 / 105.;
        let y = base_y + total_h * (start + (1. - start) * t);
        let (cx, cz) = bend(y);
        let a = i as f32 * 2.39996 + rng.range(-0.45, 0.45);
        let dir = Vec3::new(a.sin(), 0., a.cos());
        let tier = 1. + 0.13 * (t * 44. + phase).sin();
        let len = radius * (1. - t).powf(0.72 - 0.3 * form) * tier * rng.range(0.55, 1.29) + 0.13;
        let origin = Vec3::new(cx, y, cz);
        let tip = origin + dir * len - Vec3::Y * len * (rng.range(0.08, 0.48) + 0.18 - t * 0.35);
        let tint = if t > 0.78 {
            MAT_NEEDLES_SUN
        } else if rng.next_f32() < 0.5 {
            MAT_NEEDLES_MID
        } else {
            MAT_NEEDLES_DEEP
        };
        if i % 4 == 0 || (young && i % 5 == 0) {
            continue;
        }
        let b = batch.get(chunk, tint);
        for tilt in [0.18, 1.24] {
            if tilt > 1. && i % 2 == 1 {
                continue;
            }
            let side =
                (Vec3::new(-dir.z, 0., dir.x) * f32::cos(tilt) + Vec3::Y * tilt.sin()) * len * 0.39;
            // Wrap bough normals outward from the crown axis + up so conifers shade like rounded volumes.
            let radial = Vec3::new(dir.x, 0., dir.z);
            let n = (radial * 0.72 + Vec3::Y * 0.68).normalize_or_zero();
            b.tri(origin - side, origin + side, tip - side, n);
            b.tri(tip - side, origin + side, tip + side, n);
            // Shared phase per tree, with motion concentrated at branch tips.
            let level = (y - base_y) / total_h;
            for flex in [0., 0., 1., 1., 0., 1.] {
                b.wind.push([phase, 32896., level * level * flex, flex]);
            }
        }
    }
}

pub fn outer(spots: &[(f32, f32)], seed: u64) -> Vec<(usize, Mesh)> {
    let mut batch = Batch::new();
    let mut rng = Rng::new(seed);
    for &(x, z) in spots {
        add_tree(&mut batch, 0, x, z, crate::world::height(x, z), &mut rng);
    }
    // Reuse every second complete branch for the far canopy. Merge its three
    // tints into one draw per tile and keep the original trunk at all ranges.
    #[cfg(not(feature = "firstone"))]
    if !spots.is_empty() {
        let mut far = MeshBuilder::new(WORLD_MIN, WORLD_MIN);
        for b in batch.builders[1..4].iter().flatten() {
            for i in (0..b.positions.len()).step_by(12) {
                let center = (Vec3::from(b.positions[i]) + Vec3::from(b.positions[i + 1])) * 0.5;
                for j in i..i + 6 {
                    let p = Vec3::from(b.positions[j]);
                    far.push(
                        center + (p - center) * 1.15 + Vec3::new(WORLD_MIN, 0., WORLD_MIN),
                        Vec3::from(b.normals[j]),
                    );
                }
            }
        }
        if !far.positions.is_empty() {
            batch.builders[4] = Some(far);
        }
    }
    if cfg!(feature = "firstone") && !spots.is_empty() {
        // Two intersecting atlas views per tree beyond the detailed mesh ring.
        let mut proxy = MeshBuilder::new(-30., -30.);
        let mut random = Rng::new(seed);
        for &(x, z) in spots {
            let kind = if crate::world::noise(x * 0.08, z * 0.08) + random.next_f32() > 0.99 {
                2
            } else if random.next_f32() > 0.49 {
                1
            } else {
                0
            };
            let angle = random.range(0., TAU);
            let scale = if random.next_f32() < 0.18 {
                random.range(0.21, 0.45)
            } else {
                random.range(0.60, 0.95)
            };
            let h = [28., 27., 19.][kind] * scale;
            let p = Vec3::new(x, crate::world::height(x, z) - 0.25, z);
            for (offset, view) in [(0., 0.), (TAU * 0.25, 1.)] {
                let u = 0.001 + (kind as f32 * 2. + view) * 0.125;
                let d = Quat::from_rotation_y(angle + offset) * Vec3::X * h * 0.144;
                let card_n = (Quat::from_rotation_y(angle + offset) * Vec3::Z * 0.84
                    + Vec3::Y * 0.54)
                    .normalize();
                let top = p + Vec3::Y * h;
                for (v, uv, edge) in [
                    (p - d, [u, 0.999], -1.0f32),
                    (p + d, [u + 0.123, 0.999], 1.0),
                    (top - d, [u, 0.001], -1.0),
                    (top - d, [u, 0.001], -1.0),
                    (p + d, [u + 0.123, 0.999], 1.0),
                    (top + d, [u + 0.123, 0.001], 1.0),
                ] {
                    // Tilt side normals slightly outward so far cards shade like rounded crowns.
                    let n = (card_n + d.normalize_or_zero() * (edge * 0.35)).normalize();
                    proxy.push(v, n);
                    proxy.uv.push(uv);
                }
            }
        }
        batch.builders[4] = Some(proxy);
    }
    batch
        .builders
        .into_iter()
        .enumerate()
        .filter_map(|(i, b)| b.map(|v| (i, v.into_mesh(i.min(3)))))
        .collect()
}

#[cfg(feature = "firstone")]
fn add_tree(batch: &mut Batch, chunk: usize, x: f32, z: f32, ground: f32, rng: &mut Rng) {
    let kind = if crate::world::noise(x * 0.08, z * 0.08) + rng.next_f32() > 0.99 {
        2
    } else if rng.next_f32() > 0.49 {
        1
    } else {
        0
    };
    let mut bytes: &[u8] = [
        include_bytes!("firstone/A.bin").as_slice(),
        include_bytes!("firstone/B.bin").as_slice(),
        include_bytes!("firstone/D.bin").as_slice(),
    ][kind];
    let rot = Quat::from_rotation_y(rng.range(0., TAU));
    let scale = if rng.next_f32() < 0.18 {
        rng.range(0.21, 0.45)
    } else {
        rng.range(0.60, 0.95)
    };
    let origin = Vec3::new(x, ground - 0.05, z);
    let height = [28., 27., 19.][kind] * scale;
    // Bake the local slope once per tree. A ridge can shelter one stand while
    // the next catches the same gust. No terrain samples in the vertex shader.
    let sample = crate::world::height;
    let slope = Vec2::new(
        sample(x + 9., z) - sample(x - 9., z),
        sample(x, z + 9.) - sample(x, z - 9.),
    ) / 18.;
    let phase = x * 0.083 + z * 0.047;
    let aspect = (slope.clamp(Vec2::splat(-1.), Vec2::ONE) * 127.).round() + 128.;
    let packed = aspect.x * 256. + aspect.y;
    for material in [0, kind + 1] {
        let dst = batch.get(chunk, material);
        let base = dst.positions.len() as u32;
        let nv = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
        let ni = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        bytes = &bytes[8..];
        for vertex in bytes[..nv * 32].chunks_exact(32) {
            let f = |i: usize| f32::from_le_bytes(vertex[i..i + 4].try_into().unwrap());
            let p = origin + rot * Vec3::new(f(0), f(4), f(8)) * scale;
            dst.positions.push([p.x - dst.ox, p.y, p.z - dst.oz]);
            dst.normals
                .push((rot * Vec3::new(f(12), f(16), f(20))).to_array());
            // Carry gust phase and slope, normalized bend and branch flexibility through batching.
            let level = ((p.y - origin.y) / height).clamp(0., 1.);
            let flex = if material == 0 {
                0.
            } else {
                ((p - origin).xz().length() / (scale * 3.)).min(1.)
            };
            dst.wind.push([phase, packed, level * level, flex]);
            dst.uv.push([f(24), f(28)]);
        }
        bytes = &bytes[nv * 32..];
        // The imported bark mesh winds its triangles opposite the outward vertex normals.
        if material == 0 {
            for tri in bytes[..ni * 2].chunks_exact(6) {
                for edge in [0, 4, 2] {
                    let i = u16::from_le_bytes([tri[edge], tri[edge + 1]]);
                    dst.indices.push(base + i as u32);
                }
            }
        } else {
            dst.indices.extend(
                bytes[..ni * 2]
                    .chunks_exact(2)
                    .map(|i| base + u16::from_le_bytes([i[0], i[1]]) as u32),
            );
        }
        bytes = &bytes[ni * 2..];
    }
}

// Keep the sampled branches at the same coordinates as their visible foliage.
pub fn crown(
    c: &mut Commands,
    mesh: &Mesh,
    meshes: &mut Assets<Mesh>,
    origin: Vec3,
    material: &Handle<crate::meadow::Grass>,
) -> Entity {
    let coords = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let ids = mesh.indices().unwrap().iter().collect::<Vec<_>>();
    let mut hull = MeshBuilder::new(0., 0.);
    for face in ids.chunks_exact(3).step_by(9) {
        for &i in face {
            hull.push(Vec3::from(coords[i]), Vec3::Y);
        }
    }
    c.spawn((
        Name::new("Crown shade"),
        bevy::camera::visibility::RenderLayers::layer(2),
        Mesh3d(meshes.add(hull.into_mesh(0))),
        MeshMaterial3d(material.clone()),
        Transform::from_translation(origin),
    ))
    .id()
}

// Alpha-weighted box filtering avoids black fringes from transparent atlas texels.
pub fn filter_landscape(
    soil: Res<Assets<crate::stream::Terrain>>,
    pines: Res<crate::stream::Pines>,
    materials: Res<Assets<crate::meadow::Grass>>,
    mut images: ResMut<Assets<Image>>,
    mut complete: Local<bool>,
) {
    if *complete {
        return;
    }
    let mut ready = true;
    let trees = pines
        .0
        .iter()
        .filter_map(|h| materials.get(h)?.base.base_color_texture.as_ref());
    let terrain = soil.iter().flat_map(|(_, m)| {
        let ext = &m.extension;
        m.base.base_color_texture.iter().chain([
            &ext.gravel,
            &ext.stone,
            &ext.litter,
            &ext.moss,
            &ext.turf,
        ])
    });
    for tex in trees.chain(terrain) {
        let Some(image) = images.get(tex) else {
            ready = false;
            continue;
        };
        if image.texture_descriptor.mip_level_count > 1 {
            continue;
        }
        use bevy::render::render_resource::TextureFormat;
        if !matches!(
            image.texture_descriptor.format,
            TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm
        ) {
            continue;
        }
        let (mut w, mut h) = (image.width() as usize, image.height() as usize);
        let img = images.get_mut(tex).unwrap();
        let Some(data) = img.data.as_mut() else {
            continue;
        };
        let mut start = 0;
        while w >= 8 && h >= 8 && w % 2 == 0 && h % 2 == 0 {
            let end = data.len();
            data.reserve(w * h);
            for y in (0..h).step_by(2) {
                for x in (0..w).step_by(2) {
                    let mut rgb = [0u32; 3];
                    let mut a = 0;
                    for offset in [0, 1, w, w + 1] {
                        let i = start + 4 * (x + y * w + offset);
                        let alpha = data[i + 3] as u32;
                        a += alpha;
                        for k in 0..3 {
                            rgb[k] += alpha * data[i + k] as u32;
                        }
                    }
                    data.extend(rgb.map(|v| (v / a.max(1)) as u8));
                    data.push(((a + 2) / 4) as u8);
                }
            }
            start = end;
            w /= 2;
            h /= 2;
            img.texture_descriptor.mip_level_count += 1;
        }
        use bevy::image::{ImageFilterMode, ImageSampler};
        if let ImageSampler::Descriptor(desc) = &mut img.sampler {
            desc.mipmap_filter = ImageFilterMode::Linear;
            desc.min_filter = ImageFilterMode::Linear;
        } else {
            img.sampler = ImageSampler::linear();
        }
    }
    *complete = ready;
}

// Bevy 0.17 blends between cascades, but returns full light immediately past the last.
// Patch only this pinned WGSL module, leaving the shared Cargo registry untouched.
pub fn soften_boundary(mut shaders: ResMut<Assets<Shader>>, mut done: Local<bool>) {
    if *done {
        return;
    }
    use bevy::shader::Source;
    let Some(id) = shaders.iter().find_map(|(id, s)| match &s.source {
        Source::Wgsl(src)
            if src.starts_with("#define_import_path bevy_pbr::shadows")
                && src.contains("fn fetch_directional_shadow(") =>
        {
            Some(id)
        }
        _ => None,
    }) else {
        return;
    };
    *done = true;
    let Source::Wgsl(src) = &mut shaders.get_mut(id).unwrap().source else {
        return;
    };
    if src.matches("return shadow;").count() != 1 {
        warn!("Check shadow fade against the installed Bevy version");
        return;
    }
    *src = src
        .replace(
            "return shadow;",
            r#"
    let limit = (*light).cascades[(*light).num_cascades - 1u].far_bound;
    return mix(shadow, 1.0, smoothstep(limit * 0.66, limit, -view_z));"#,
        )
        .into();
    info!("Directional shadow fade installed");
}
