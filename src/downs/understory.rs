//! Small woodland islands around mature trunks. All patches instance the same
//! fern, stone and brush meshes. Distant pasture stays open.
use super::*;
use std::{collections::HashMap, f32::consts::TAU};

pub struct UnderstoryPlugin;

impl Plugin for UnderstoryPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Floor> {
            prepass_enabled: false,
            shadows_enabled: false,
            ..default()
        })
        .add_systems(Startup, init.after(woods::init))
        .add_systems(Update, populate.after(woods::update));
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct Floor {
    #[uniform(0)]
    sun_kind: Vec4,
    #[uniform(1)]
    breeze: Vec4,
    #[texture(2)]
    #[sampler(3)]
    diffuse: Handle<Image>,
    #[texture(4)]
    shade: Handle<Image>,
    #[texture(5)]
    wind: Handle<Image>,
    #[texture(6)]
    clouds: Handle<Image>,
    #[uniform(7)]
    sky: Vec4,
}
impl Material for Floor {
    fn vertex_shader() -> ShaderRef {
        "downs_understory.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.45)
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        desc: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        desc.primitive.cull_mode = None;
        super::mark_web_perf(desc);
        Ok(())
    }
}

#[derive(Resource)]
struct Plants {
    ferns: [Handle<Mesh>; 4],
    boulder: Handle<Mesh>,
    brush: [Handle<Mesh>; 2],
    wood: Handle<Mesh>,
    materials: [Handle<Floor>; 3],
    cell: Option<IVec2>,
    active: HashMap<[u32; 2], Vec<Entity>>,
}

fn init(
    mut c: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<Floor>>,
    trees: Res<woods::Woods>,
    wind: Res<wind::WindField>,
    state: Res<SceneState>,
) {
    let mut material = |kind, path| {
        mats.add(Floor {
            sun_kind: Vec4::new(0., 1., 0., kind),
            breeze: Vec4::ZERO,
            sky: Vec4::ZERO,
            diffuse: load_repeating(&assets, path),
            shade: trees.shade.clone(),
            wind: wind.texture.clone(),
            clouds: state._clouds.clone(),
        })
    };
    c.insert_resource(Plants {
        ferns: std::array::from_fn(|i| {
            assets.load(format!("rocks/fern_02/fern_02.gltf#Mesh{i}/Primitive0"))
        }),
        boulder: assets.load("rocks/boulder_01/stone.gltf#Mesh0/Primitive0"),
        brush: [meshes.add(bramble(11)), meshes.add(bramble(83))],
        wood: meshes.add(deadfall()),
        materials: [
            material(0., "rocks/fern_02/textures/fern_02_diff_1k.png"),
            material(1., "rocks/boulder_01/textures/boulder_01_diff_1k.png"),
            material(2., "bark_brown_02.png"),
        ],
        cell: None,
        active: default(),
    });
}

fn populate(
    mut c: Commands,
    mut plants: ResMut<Plants>,
    trees: Res<woods::Woods>,
    wind: Res<wind::WindField>,
    state: Res<SceneState>,
    weather: Res<weather::WeatherState>,
    cam: Single<&Transform, With<DownsCamera>>,
    mut mats: ResMut<Assets<Floor>>,
) {
    let tod = state.time_of_day();
    let sun = tod.light_dir;
    let day = tod.day.clamp(0.0, 0.99);
    let cover = (0.47 + 0.06 * (wind.time * 0.025).sin() + weather.overcast * 0.48).min(0.98);
    for (_, m) in mats.iter_mut() {
        let kind = m.sun_kind.w.floor();
        m.sun_kind = sun.extend(kind + day);
        m.breeze = Vec4::new(wind.center.x, wind.center.y, wind.time, wind.strength);
        m.sky = Vec4::new(state.drift.x, state.drift.y, cover, wind::WIND_SPAN);
    }
    let cell = (cam.translation.xz() / 6.).round().as_ivec2();
    if plants.cell == Some(cell) {
        return;
    }
    plants.cell = Some(cell);
    let mut old = std::mem::take(&mut plants.active);
    let centre = cell.as_vec2() * 6.;
    for (base, size, breadth) in trees.planting() {
        if size < 1.1 || centre.distance_squared(base.xz()) > 38. * 38. {
            continue;
        }
        let key = [base.x.to_bits(), base.z.to_bits()];
        let ids = old
            .remove(&key)
            .unwrap_or_else(|| patch(&mut c, &plants, base.xz(), size * breadth));
        plants.active.insert(key, ids);
    }
    for e in old.into_values().flatten() {
        c.entity(e).despawn();
    }
}

// Stable random stream per root. Neither culling order nor camera motion changes the plants.
struct Seed(u32);
impl Seed {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.
    }
}

fn patch(c: &mut Commands, plants: &Plants, p: Vec2, spread: f32) -> Vec<Entity> {
    let mut seed = Seed(p.x.to_bits().rotate_left(13) ^ p.y.to_bits().rotate_right(9));
    let mut ids = Vec::new();
    let mut place =
        |at: Vec2, mesh: &Handle<Mesh>, kind: usize, scale: Vec3, yaw: f32, buried: f32| {
            let ground = terrain_height(at);
            if ground < 0.14 || puddle_depth(at, ground) > 0. {
                return;
            }
            let mut pose = Transform::from_xyz(at.x, ground - buried, at.y)
                .with_scale(scale)
                .with_rotation(Quat::from_rotation_y(yaw));
            if mesh == &plants.wood {
                let axis = (pose.rotation * Vec3::X).xz() * scale.x;
                let grade =
                    (terrain_height(at + axis) - terrain_height(at - axis)) / (2. * scale.x);
                pose.rotation *= Quat::from_rotation_z(grade.atan());
            }
            ids.push(
                c.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(plants.materials[kind].clone()),
                    pose,
                    NotShadowCaster,
                ))
                .id(),
            );
        };
    let heading = seed.next() * TAU;
    let side = Vec2::from_angle(heading);
    let vigorous = spread > 2.1;
    let rocky = seed.next() < 0.31;
    let bank = (p.x - river_center(p.y)).abs() - river_half_width(p.y) < 24.;
    if rocky {
        for k in 0..3 {
            let offset = Vec2::from_angle(heading + k as f32 * 0.79) * (0.56 + seed.next() * 0.65);
            let s = (0.86 + 0.53 * seed.next()) / (1. + 0.44 * k as f32);
            place(
                p + offset,
                &plants.boulder,
                1,
                Vec3::new(s, 0.78 * s, s),
                seed.next() * TAU,
                0.16 * s,
            );
        }
    } else if vigorous && seed.next() < 0.45 {
        place(
            p + side * 0.84,
            &plants.wood,
            2,
            Vec3::splat(0.72 + seed.next() * 0.64),
            -heading - 1.3,
            0.03,
        );
    }
    if vigorous || bank || seed.next() < 0.52 {
        let count = if vigorous { 3 } else { 2 };
        for i in 0..count {
            let d = Vec2::from_angle(heading + 2.9 + i as f32 * 0.82);
            let at = p + d * (0.6 + seed.next() * 1.06);
            let s = (0.74 + 0.8 * seed.next()) * (1. - i as f32 * 0.15);
            place(
                at,
                &plants.brush[i % 2],
                2,
                Vec3::new(s, s * (0.82 + seed.next() * 0.47), s),
                seed.next() * TAU,
                0.04,
            );
        }
    }
    if vigorous || bank || seed.next() < 0.45 {
        let count = if vigorous && bank {
            5
        } else if vigorous {
            4
        } else {
            2
        };
        for i in 0..count {
            let d = Vec2::from_angle(heading + 1.06 + i as f32 * 0.46);
            let at = p + d * (0.65 + seed.next() * 1.45);
            let s = 1.35 + seed.next() * 0.78;
            let variant = if i == 0 {
                usize::from(rocky)
            } else {
                2 + i % 2
            };
            place(
                at,
                &plants.ferns[variant],
                0,
                Vec3::new(s, s * 1.27, s),
                seed.next() * TAU,
                0.024,
            );
        }
    }
    ids
}

#[derive(Default)]
struct Brush {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}
impl Brush {
    fn vertex(&mut self, p: Vec3, n: Vec3, uv: [f32; 2]) {
        self.pos.push(p.to_array());
        self.normal.push(n.to_array());
        self.uv.push(uv);
    }
    fn stem(&mut self, a: Vec3, b: Vec3, r: f32, tip: f32, sides: u32) {
        let dir = (b - a).normalize();
        let u = dir.any_orthonormal_vector();
        let v = dir.cross(u);
        let base = self.pos.len() as u32;
        for i in 0..=sides {
            let f = i as f32 / sides as f32;
            let angle = TAU * f;
            let n = u * angle.cos() + v * angle.sin();
            // Negative UVs identify bark. Offset heavy trunks by one repeat to pin them in wind.
            let tag = if sides > 3 { 1. } else { 0. };
            self.vertex(a + n * r, n, [f, -1. - tag]);
            self.vertex(b + n * tip, n, [f, -0.12 - tag]);
            if i < sides {
                let t = base + i * 2;
                self.idx.extend([t, t + 1, t + 2, t + 1, t + 3, t + 2]);
            }
        }
        if sides > 3 {
            let centre = self.pos.len() as u32;
            self.vertex(a, -dir, [0.5, -1.45]);
            self.vertex(b, dir, [0.5, -1.45]);
            for j in 0..sides {
                let k = base + j * 2;
                self.idx
                    .extend([centre, k + 2, k, centre + 1, k + 1, k + 3]);
            }
        }
    }
    fn leaf(&mut self, p: Vec3, d: Vec3, size: f32) {
        let i = self.pos.len() as u32;
        let cross = d.cross(Vec3::Y).normalize();
        let tip = p + (d - Vec3::Y * 0.19) * size;
        let heart = p + d * size * 0.43;
        let n = cross.cross(d).normalize();
        self.vertex(p, n, [0., 0.]);
        self.vertex(heart, n, [0.46, 0.]);
        self.vertex(tip, n, [1., 0.]);
        for side in [-1., 1.] {
            self.vertex(
                heart + (cross * side * 0.29 - Vec3::Y * 0.09) * size,
                (n + cross * side * 0.5).normalize(),
                [0.46, 1.],
            );
        }
        self.idx.extend([
            i,
            i + 1,
            i + 3,
            i + 1,
            i + 2,
            i + 3,
            i,
            i + 4,
            i + 1,
            i + 1,
            i + 4,
            i + 2,
        ]);
    }
    fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_indices(Indices::U32(self.idx))
    }
}

fn bramble(key: u32) -> Mesh {
    let mut seed = Seed(key);
    let mut mesh = Brush::default();
    for i in 0..9 {
        let theta = i as f32 * 2.4 + seed.next() * 0.64;
        let forward = Vec3::new(theta.cos(), 0., theta.sin());
        let side = forward.cross(Vec3::Y);
        let w = 0.27 + seed.next() * 0.53;
        let h = 1.24 - 0.69 * w + seed.next() * 0.26;
        let mut prev = forward * 0.13;
        for j in 1..=6 {
            let t = j as f32 / 6.;
            let node = forward * w * t * t + Vec3::Y * h * t * (1.7 - 0.7 * t);
            mesh.stem(prev, node, 0.013 - 0.01 * t, 0.011 - 0.01 * t, 3);
            if j > 1 {
                let branch = (side * if (i + j) % 2 == 0 { 1. } else { -1. }
                    + Vec3::Y * 0.33
                    + forward * 0.5)
                    .normalize();
                let shoot = node + branch * (0.1 + 0.17 * seed.next());
                mesh.stem(node, shoot, 0.004, 0.0015, 3);
                for k in 0..5 {
                    let leaf_dir = if k == 4 {
                        branch
                    } else {
                        (branch * 0.53
                            + branch.cross(Vec3::Y) * (if k % 2 == 0 { 1. } else { -1. })
                            + Vec3::Y * (seed.next() - 0.38))
                            .normalize()
                    };
                    mesh.leaf(
                        node.lerp(shoot, 0.22 + k as f32 * 0.195),
                        leaf_dir,
                        0.09 + 0.109 * seed.next(),
                    );
                }
            }
            prev = node;
        }
    }
    mesh.finish()
}

fn deadfall() -> Mesh {
    let mut mesh = Brush::default();
    let a = Vec3::new(-1.15, 0.078, 0.);
    let b = Vec3::new(0.28, 0.21, 0.14);
    mesh.stem(a, b, 0.19, 0.136, 9);
    mesh.stem(b, Vec3::new(1.65, 0.08, 0.), 0.14, 0.083, 9);
    mesh.stem(b, Vec3::new(0.62, 0.59, 0.32), 0.084, 0.04, 6);
    mesh.stem(b, Vec3::new(0.93, 0.49, -0.42), 0.063, 0.026, 6);
    mesh.finish()
}
