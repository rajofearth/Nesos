//! Procedural forest dressing: layered evergreens, root flares, meadow grass and mossy boulders.
//! Geometry is accumulated per world chunk and material, then uploaded as one mesh per bucket.

use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};

const WORLD_MIN: f32 = -250.0;
const WORLD_SIZE: f32 = 500.0;
const CHUNK_COUNT: usize = 6;
const CHUNK_SIZE: f32 = WORLD_SIZE / CHUNK_COUNT as f32;
const MIN_GROUND: f32 = 0.86;

const VIEWPOINT_X: f32 = 0.0;
const VIEWPOINT_Z: f32 = 220.0;

const MAT_BARK: usize = 0;
const MAT_NEEDLES_DEEP: usize = 1;
const MAT_NEEDLES_MID: usize = 2;
const MAT_NEEDLES_SUN: usize = 3;
const MAT_GRASS: usize = 4;
const MAT_GRASS_DRY: usize = 5;
const MAT_ROCK: usize = 6;
const MAT_MOSS: usize = 7;
const MAT_COUNT: usize = 8;

const MAT_NAMES: [&str; MAT_COUNT] = [
    "Forest bark",
    "Forest needles deep",
    "Forest needles mid",
    "Forest needles sun",
    "Forest grass",
    "Forest grass dry",
    "Forest rock",
    "Forest moss",
];

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    assets: &AssetServer,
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
        mat.alpha_mode = AlphaMode::Mask(0.35);
        mat.cull_mode = None;
        mat.double_sided = true;
        mat.reflectance = 0.04;
        mat.perceptual_roughness = 1.;
    }
    let bark = mats.get_mut(&mat_handles[0]).unwrap();
    bark.base_color = Color::srgb(0.76, 0.76, 0.76);
    bark.base_color_texture = Some(crate::world::texture(assets, "bark_brown_02.png"));
    let mut batch = Batch::new();

    let tree_spots = plant_trees(&mut batch);
    scatter_grass(&mut batch);
    scatter_meadow_grass(&mut batch);
    scatter_rocks(&mut batch, &tree_spots);

    flush(commands, meshes, &mat_handles, batch);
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
        mats.add(make(Color::srgb(0.21, 0.41, 0.12), 0.90, 0.25)),
        mats.add(make(Color::srgb(0.46, 0.43, 0.21), 0.92, 0.25)),
        mats.add(make(Color::srgb(0.37, 0.38, 0.40), 0.90, 0.34)),
        mats.add(make(Color::srgb(0.26, 0.37, 0.16), 0.95, 0.22)),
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
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    fn new(ox: f32, oz: f32) -> Self {
        Self {
            ox,
            oz,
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
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, n: Vec3) {
        self.push(a, n);
        self.push(b, n);
        self.push(c, n);
    }

    #[inline]
    fn tri_outward(&mut self, a: Vec3, b: Vec3, c: Vec3, interior: Vec3) -> Option<Vec3> {
        let (a, b, c, n) = orient_outward(a, b, c, interior)?;
        self.tri(a, b, c, n);
        Some(n)
    }

    /// Two-sided triangle with custom normals; `facing` picks the front winding.
    fn tri_double(&mut self, a: Vec3, b: Vec3, c: Vec3, normal: Vec3, facing: Vec3) {
        let geo = (b - a).cross(c - a);
        if geo.dot(facing) >= 0.0 {
            self.tri(a, b, c, normal);
            self.tri(a, c, b, normal);
        } else {
            self.tri(a, c, b, normal);
            self.tri(a, b, c, normal);
        }
    }

    fn into_mesh(self, mat: usize) -> Mesh {
        let uvs: Vec<[f32; 2]> = self
            .positions
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if (1..=3).contains(&mat) {
                    [[0., 0.], [1., 0.], [0., 1.], [0., 1.], [1., 0.], [1., 1.]][i % 6]
                } else {
                    [(p[0] + p[2]) * 0.58, p[1] * 0.31]
                }
            })
            .collect();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

#[inline]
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
    mat_handles: &[Handle<StandardMaterial>],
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
        let mesh = meshes.add(builder.into_mesh(mat));
        commands.spawn((
            Name::new(MAT_NAMES[mat]),
            Mesh3d(mesh),
            MeshMaterial3d(mat_handles[mat].clone()),
            Transform::from_xyz(ox, 0.0, oz),
        ));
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

fn hash2(ix: i32, iz: i32, seed: u32) -> f32 {
    let mut h = (ix as u32).wrapping_mul(0x27d4_eb2d)
        ^ (iz as u32).wrapping_mul(0x1656_67b1)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn value_noise(x: f32, z: f32, seed: u32) -> f32 {
    let xf = x.floor();
    let zf = z.floor();
    let ix = xf as i32;
    let iz = zf as i32;
    let tx = x - xf;
    let tz = z - zf;
    let sx = tx * tx * (3.0 - 2.0 * tx);
    let sz = tz * tz * (3.0 - 2.0 * tz);
    let a = hash2(ix, iz, seed);
    let b = hash2(ix + 1, iz, seed);
    let c = hash2(ix, iz + 1, seed);
    let d = hash2(ix + 1, iz + 1, seed);
    lerp(lerp(a, b, sx), lerp(c, d, sx), sz)
}

fn fbm(x: f32, z: f32, seed: u32, octaves: u32) -> f32 {
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut sum = 0.0;
    let mut norm = 0.0;
    for i in 0..octaves {
        sum += amp * value_noise(x * freq, z * freq, seed.wrapping_add(i * 101));
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm
}

fn forest_density(x: f32, z: f32) -> f32 {
    let broad = fbm(x * 0.0085 + 11.3, z * 0.0085 - 4.7, 7, 4);
    let mid = fbm(x * 0.026 - 3.1, z * 0.026 + 8.9, 31, 3);
    let fine = value_noise(x * 0.075, z * 0.075, 53);
    let mix = broad * 0.64 + mid * 0.28 + fine * 0.08;
    0.03 + 0.93 * smoothstep(0.45, 0.62, mix)
}

fn too_close(spots: &[(f32, f32)], x: f32, z: f32, radius: f32) -> bool {
    let r2 = radius * radius;
    spots.iter().any(|&(sx, sz)| {
        let dx = x - sx;
        let dz = z - sz;
        dx * dx + dz * dz < r2
    })
}

/// Keep the south-shore spawn point and its sightline toward the island interior open.
fn in_start_clearing(x: f32, z: f32) -> bool {
    let dx = x - VIEWPOINT_X;
    let dz = z - VIEWPOINT_Z;
    if dx * dx + dz * dz < 4.0 * 4.0 {
        return true;
    }
    if (110.0..220.0).contains(&z) {
        let half_width = 1.8 + 0.025 * (VIEWPOINT_Z - z);
        if dx.abs() < half_width {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Evergreens
// ---------------------------------------------------------------------------

fn plant_trees(batch: &mut Batch) -> Vec<(f32, f32)> {
    let mut rng = Rng::new(0x51a7_c0de_1234_5678);
    let mut spots: Vec<(f32, f32)> = Vec::new();

    let cell = 6.2_f32;
    let span = WORLD_SIZE - 4.0;
    let n = (span / cell).floor() as i32;
    let start = WORLD_MIN + 2.0 + (span - n as f32 * cell) * 0.5;

    for gz in 0..n {
        for gx in 0..n {
            let x = start + (gx as f32 + 0.5 + rng.range(-0.42, 0.42)) * cell;
            let z = start + (gz as f32 + 0.5 + rng.range(-0.42, 0.42)) * cell;
            if in_start_clearing(x, z) {
                continue;
            }
            if rng.next_f32() > forest_density(x, z).max(if z > 130. { 0.91 } else { 0.43 }) {
                continue;
            }
            if too_close(&spots, x, z, 4.2) {
                continue;
            }

            let ground = crate::world::height(x, z);
            if ground < MIN_GROUND {
                continue;
            }
            let d = 1.3;
            let hx1 = crate::world::height(x + d, z);
            let hx0 = crate::world::height(x - d, z);
            let hz1 = crate::world::height(x, z + d);
            let hz0 = crate::world::height(x, z - d);
            if hx1.min(hx0).min(hz1).min(hz0) < MIN_GROUND {
                continue;
            }
            let slope_x = (hx1 - hx0) / (2.0 * d);
            let slope_z = (hz1 - hz0) / (2.0 * d);
            if slope_x * slope_x + slope_z * slope_z > 0.56 * 0.56 {
                continue;
            }

            let chunk = Batch::chunk_of(x, z);
            add_tree(batch, chunk, x, z, ground, &mut rng);
            spots.push((x, z));
        }
    }
    spots
}

fn add_tree(batch: &mut Batch, chunk: usize, x: f32, z: f32, ground: f32, rng: &mut Rng) {
    let total_h = 12.0 + 12.3 * rng.next_f32().powf(1.3);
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
        let sides = 7usize;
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

    let start = rng.range(0.16, 0.43);
    let radius = total_h * rng.range(0.125, 0.21);
    for i in 0..105 {
        let t = i as f32 / 105.;
        let y = base_y + total_h * (start + (1. - start) * t);
        let (cx, cz) = bend(y);
        let a = i as f32 * 2.39996 + rng.range(-0.45, 0.45);
        let dir = Vec3::new(a.sin(), 0., a.cos());
        let len = radius * (1. - t).powf(0.65) * rng.range(0.55, 1.29) + 0.13;
        let origin = Vec3::new(cx, y, cz);
        let tip = origin + dir * len - Vec3::Y * len * rng.range(0.1, 0.62);
        let tint = if t > 0.78 {
            MAT_NEEDLES_SUN
        } else if rng.next_f32() < 0.5 {
            MAT_NEEDLES_MID
        } else {
            MAT_NEEDLES_DEEP
        };
        let b = batch.get(chunk, tint);
        for tilt in [0.18, 1.24] {
            let side =
                (Vec3::new(-dir.z, 0., dir.x) * f32::cos(tilt) + Vec3::Y * tilt.sin()) * len * 0.45;
            let n = (tip - origin).cross(side).normalize_or_zero();
            b.tri(origin - side, origin + side, tip - side, n);
            b.tri(tip - side, origin + side, tip + side, n);
        }
    }
}

fn scatter_grass(batch: &mut Batch) {
    let mut rng = Rng::new(0x6772_6173_7321_0001);
    let cell = 3.6_f32;
    let span = WORLD_SIZE - 8.0;
    let n = (span / cell).floor() as i32;
    let start = WORLD_MIN + 4.0 + (span - n as f32 * cell) * 0.5;

    for gz in 0..n {
        for gx in 0..n {
            let x = start + (gx as f32 + 0.5 + rng.range(-0.44, 0.44)) * cell;
            let z = start + (gz as f32 + 0.5 + rng.range(-0.44, 0.44)) * cell;
            let patch = value_noise(x * 0.045, z * 0.045, 71);
            let fine = value_noise(x * 0.12, z * 0.12, 83);
            let density = 0.18 + 0.82 * smoothstep(0.30, 0.72, patch * 0.65 + fine * 0.35);
            if rng.next_f32() > density * 0.72 {
                continue;
            }
            let ground = crate::world::height(x, z);
            if ground < MIN_GROUND {
                continue;
            }
            let dry = value_noise(x * 0.03 + 5.0, z * 0.03 - 2.0, 97) * 0.7 + rng.next_f32() * 0.3;
            let mat = if dry > 0.63 { MAT_GRASS_DRY } else { MAT_GRASS };
            let chunk = Batch::chunk_of(x, z);
            add_grass_tuft(batch, chunk, x, z, ground, mat, &mut rng);
        }
    }
}

/// Extra-dense meadow around the spawn clearing and along its open sightline.
fn scatter_meadow_grass(batch: &mut Batch) {
    let mut rng = Rng::new(0x6d65_6164_6f77_0003);
    let cell = 0.34_f32;
    let x_min = -37.5_f32;
    let x_max = 37.5_f32;
    let z_min = 107.0_f32;
    let z_max = 250.0_f32;
    let nx = ((x_max - x_min) / cell).floor() as i32;
    let nz = ((z_max - z_min) / cell).floor() as i32;

    for gz in 0..nz {
        for gx in 0..nx {
            let x = x_min + (gx as f32 + 0.5 + rng.range(-0.45, 0.45)) * cell;
            let z = z_min + (gz as f32 + 0.5 + rng.range(-0.45, 0.45)) * cell;
            let dx = x - VIEWPOINT_X;
            let dz = z - VIEWPOINT_Z;
            let dist = (dx * dx + dz * dz).sqrt();
            let circle_w = 1.0 - smoothstep(28.0, 36.0, dist);
            let half_width = 1.8 + 0.025 * (VIEWPOINT_Z - z);
            let wedge_w = if (108.0..VIEWPOINT_Z).contains(&z) {
                1.0 - smoothstep(0.72, 1.0, dx.abs() / (half_width + 1.5))
            } else {
                0.0
            };
            let zone = circle_w.max(wedge_w);
            if zone <= 0.0 {
                continue;
            }
            let patch = value_noise(x * 0.06 + 1.7, z * 0.06 - 3.1, 211);
            let density = (0.40 + 0.52 * smoothstep(0.25, 0.75, patch)) * zone;
            if rng.next_f32() > density {
                continue;
            }
            let ground = crate::world::height(x, z);
            if ground < MIN_GROUND {
                continue;
            }
            let dry = value_noise(x * 0.03 + 5.0, z * 0.03 - 2.0, 97) * 0.7 + rng.next_f32() * 0.3;
            let mat = if dry > 0.63 { MAT_GRASS_DRY } else { MAT_GRASS };
            let chunk = Batch::chunk_of(x, z);
            add_grass_tuft(batch, chunk, x, z, ground, mat, &mut rng);
        }
    }
}

fn add_grass_tuft(
    batch: &mut Batch,
    chunk: usize,
    x: f32,
    z: f32,
    ground: f32,
    mat: usize,
    rng: &mut Rng,
) {
    let builder = batch.get(chunk, mat);
    let blades = if rng.next_f32() < 0.35 { 5 } else { 4 };
    let scale = rng.range(0.35, 0.74);
    let lean_bias = rng.range(0.08, 0.29) * scale;
    let base_rot = rng.range(0.0, TAU);
    let base = Vec3::new(x, ground - 0.04, z);
    let up = Vec3::Y;

    for b in 0..blades {
        let ang = base_rot + b as f32 * 2.399_963_2 + rng.range(-0.35, 0.35);
        let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let half_w = rng.range(0.008, 0.018) * scale;
        let blade_h = rng.range(0.55, 1.12) * scale;
        let lean = lean_bias * rng.range(0.45, 1.15);
        let root = base + dir * (rng.range(0.0, 0.14) * scale);

        let root_l = root - side * half_w;
        let root_r = root + side * half_w;
        let mid_c = root + dir * (lean * 0.38) + up * (blade_h * 0.58);
        let mid_l = mid_c - side * (half_w * 0.68);
        let mid_r = mid_c + side * (half_w * 0.68);
        let tip = root + dir * lean + up * blade_h;

        let normal = (up + dir * 0.35 + side * rng.range(-0.12, 0.12)).normalize();
        builder.tri_double(root_l, root_r, mid_r, normal, dir);
        builder.tri_double(root_l, mid_r, mid_l, normal, dir);
        builder.tri_double(mid_l, mid_r, tip, normal, dir);
    }
}

// ---------------------------------------------------------------------------
// Mossy boulders
// ---------------------------------------------------------------------------

fn scatter_rocks(batch: &mut Batch, tree_spots: &[(f32, f32)]) {
    let mut rng = Rng::new(0x524f_434b_5300_0002);
    let cell = 12.5_f32;
    let span = WORLD_SIZE - 8.0;
    let n = (span / cell).floor() as i32;
    let start = WORLD_MIN + 4.0 + (span - n as f32 * cell) * 0.5;

    for gz in 0..n {
        for gx in 0..n {
            let x = start + (gx as f32 + 0.5 + rng.range(-0.44, 0.44)) * cell;
            let z = start + (gz as f32 + 0.5 + rng.range(-0.44, 0.44)) * cell;
            let broad = fbm(x * 0.018 + 4.2, z * 0.018 - 9.1, 131, 3);
            let fine = value_noise(x * 0.06, z * 0.06, 149);
            let density = smoothstep(0.50, 0.72, broad * 0.8 + fine * 0.2) * 0.6 + 0.02;
            if rng.next_f32() > density {
                continue;
            }
            if crate::world::height(x, z) < MIN_GROUND {
                continue;
            }

            let cluster_scale = 0.65 + 1.25 * rng.next_f32().powf(1.5);
            let count = 1
                + if rng.next_f32() < 0.55 { 1 } else { 0 }
                + if rng.next_f32() < 0.22 { 1 } else { 0 };
            let cluster_rot = rng.range(0.0, TAU);

            for b in 0..count {
                let (bx, bz, r) = if b == 0 {
                    (x, z, cluster_scale * rng.range(0.65, 1.0))
                } else {
                    let a = cluster_rot + (b - 1) as f32 * 2.3 + rng.range(-0.4, 0.4);
                    let dist = cluster_scale * rng.range(0.55, 1.05);
                    (
                        x + a.cos() * dist,
                        z + a.sin() * dist,
                        cluster_scale * rng.range(0.32, 0.62),
                    )
                };
                if bx < WORLD_MIN + 3.0
                    || bx > WORLD_MIN + WORLD_SIZE - 3.0
                    || bz < WORLD_MIN + 3.0
                    || bz > WORLD_MIN + WORLD_SIZE - 3.0
                {
                    continue;
                }
                let vx = bx - VIEWPOINT_X;
                let vz = bz - VIEWPOINT_Z;
                if vx * vx + vz * vz < 16.0 {
                    continue;
                }
                if too_close(tree_spots, bx, bz, 2.2 + r * 0.5) {
                    continue;
                }

                let by = crate::world::height(bx, bz);
                if by < MIN_GROUND {
                    continue;
                }
                let probe = r * 0.7;
                let p1 = crate::world::height(bx + probe, bz);
                let p2 = crate::world::height(bx - probe, bz);
                let p3 = crate::world::height(bx, bz + probe);
                let p4 = crate::world::height(bx, bz - probe);
                let lo = p1.min(p2).min(p3).min(p4);
                let hi = p1.max(p2).max(p3).max(p4);
                if lo < MIN_GROUND || (hi - lo) / (2.0 * probe) > 0.42 {
                    continue;
                }

                let mossy = rng.next_f32() < 0.42;
                let chunk = Batch::chunk_of(bx, bz);
                add_rock(batch, chunk, bx, bz, by, r, mossy, &mut rng);
            }
        }
    }
}

fn add_rock(
    batch: &mut Batch,
    chunk: usize,
    x: f32,
    z: f32,
    ground: f32,
    radius: f32,
    mossy: bool,
    rng: &mut Rng,
) {
    let (verts, faces) = icosahedron();
    let rot = rng.range(0.0, TAU);
    let (rs, rc) = rot.sin_cos();
    let sx = radius * rng.range(0.85, 1.20);
    let sy = radius * rng.range(0.58, 0.86);
    let sz = radius * rng.range(0.82, 1.18);
    let cy = ground + sy * 0.34;
    let seed = rng.range(0.0, 40.0);
    let floor = ground - 0.45;
    let interior = Vec3::new(x, cy, z);

    let transform = |dir: Vec3| -> Vec3 {
        let p = rock_point(dir, seed);
        let rx = p.x * rc - p.z * rs;
        let rz = p.x * rs + p.z * rc;
        Vec3::new(x + rx * sx, (cy + p.y * sy).max(floor), z + rz * sz)
    };

    for face in faces.iter() {
        let a = verts[face[0]];
        let b = verts[face[1]];
        let c = verts[face[2]];
        let ab = (a + b).normalize();
        let bc = (b + c).normalize();
        let ca = (c + a).normalize();
        let tris = [(a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca)];
        for (da, db, dc) in tris {
            let pa = transform(da);
            let pb = transform(db);
            let pc = transform(dc);
            let Some((oa, ob, oc, n)) = orient_outward(pa, pb, pc, interior) else {
                continue;
            };
            if mossy && n.y > 0.42 {
                batch.get(chunk, MAT_MOSS).tri(oa, ob, oc, n);
            } else {
                batch.get(chunk, MAT_ROCK).tri(oa, ob, oc, n);
            }
        }
    }
}

fn rock_point(dir: Vec3, seed: f32) -> Vec3 {
    let d = dir.normalize();
    let bump = 1.0
        + 0.15 * (d.x * 3.1 + seed).sin()
        + 0.12 * (d.y * 4.3 - seed * 1.7).sin()
        + 0.10 * (d.z * 5.2 + seed * 0.6).cos()
        + 0.06 * ((d.x + d.z) * 7.3 + seed).sin();
    d * bump
}

fn icosahedron() -> ([Vec3; 12], [[usize; 3]; 20]) {
    let t = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let raw = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ];
    let mut verts = [Vec3::ZERO; 12];
    for (i, p) in raw.iter().enumerate() {
        verts[i] = Vec3::from_array(*p).normalize();
    }
    let faces = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    (verts, faces)
}
