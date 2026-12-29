//! Seven woodland trees (three Poly Haven CC0 oaks + Silver Birch + Streamside Alder + Woodland Maple + Highland Spruce/Fir).
//! Near 3D meshes and far 4-azimuth billboards share root collar, bark tone, and crown volume.
use super::*;

const CLOSE_TREE_RADIUS: f32 = 35.0; // 1 m reserve beyond the 26-34 m shader crossfade
const STAND_RADIUS: f32 = 476.0; // covers full 435 m billboard visibility even at max 39.6 m origin offset
const SHADE_FADE_START: f32 = 350.0;
const SHADE_MAX_RADIUS: f32 = 418.0; // strictly inside 435 m billboard cutoff (fixes BUG-01C)

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Canopy {
    #[uniform(0)]
    pub sun: Vec4,
    #[uniform(1)]
    pub sky: Vec4,
    #[texture(2)]
    #[sampler(3)]
    atlas: Handle<Image>,
    #[texture(5)]
    bark: Handle<Image>,
    #[texture(6)]
    birch_bark: Handle<Image>,
    #[texture(7)]
    alder_bark: Handle<Image>,
    #[texture(8)]
    maple_bark: Handle<Image>,
    #[texture(9)]
    pine_bark: Handle<Image>,
    #[texture(4)]
    clouds: Handle<Image>,
}
impl Material for Canopy {
    fn vertex_shader() -> ShaderRef {
        "downs_woods.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.4)
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        desc: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        desc.primitive.cull_mode = None;
        desc.multisample.alpha_to_coverage_enabled = desc.multisample.count > 1;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Tree {
    base: Vec3,
    size: f32,
    angle: f32,
    breadth: f32,
    kind: usize,
}
impl Tree {
    fn new(p: Vec2, size: f32, angle: f32, breadth: f32) -> Self {
        Self {
            base: Vec3::new(p.x, terrain_height(p) - 0.09 * size, p.y),
            size,
            angle,
            breadth,
            kind: 0,
        }
    }

    fn species(mut self, kind: usize) -> Self {
        self.kind = kind;
        // Larger forked canopies and slender birches/conifers need less horizontal scaling;
        // alder keeps a lush rounded riverbank crown and maple spreads broadly.
        self.breadth *= [1., 0.91, 0.9, 0.86, 0.94, 0.98, 0.92][kind];
        self
    }
}

fn stands(origin: Vec2) -> Vec<Tree> {
    let mut trees = Vec::with_capacity(8500);
    // Break the valley into broad stands with gaps across pasture and the floodplain.
    for iz in -72..=72 {
        for ix in -72..=72 {
            let cell = origin / 7. + Vec2::new(ix as f32, iz as f32);
            let r = |n: f32| hash21(cell + Vec2::new(n, 37. - n));
            let p = cell * 7. + Vec2::new(r(3.), r(4.)) * 5.8;
            if p.distance_squared(origin) > STAND_RADIUS * STAND_RADIUS
                || p.distance_squared(Vec2::new(-58., 42.)) < 48. * 48.
            {
                continue;
            }
            let bank = (p.x - river_center(p.y)).abs() - river_half_width(p.y);
            if bank < 4. {
                continue;
            }
            let grove = snoise(p * 0.009 + Vec2::new(2.7, 3.8)) * 0.72 + snoise(p * 0.031) * 0.28;
            let riparian = 1. - smoothstep(5., 22., bank);
            let bank_group = snoise(p * 0.043 + Vec2::new(6.1, -4.9));
            let density = smoothstep(-0.035, 0.27, grove) * 0.94
                + riparian * smoothstep(0.11, 0.52, bank_group) * 0.78;
            if r(6.) >= density {
                continue;
            }
            let h = terrain_height(p);
            if h < 0.35 || puddle_depth(p, h) > 0. {
                continue;
            }
            let size = (1.15 + 1.75 * r(7.) + 0.65 * grove) * (1. - 0.26 * riparian);

            // Streamside Alder (kind 4) clusters predominantly in lush riparian pockets along
            // riverbanks and damp floodplain edges.
            let alder_patch = snoise(p * 0.018 + Vec2::new(11.4, -7.2));
            let damp_bench = (1. - smoothstep(1.2, 6.2, h)) * (1. - smoothstep(18., 52., bank));
            let alder_chance = smoothstep(
                -0.32,
                0.34,
                alder_patch * 0.45 + 0.85 * riparian + 0.55 * damp_bench,
            ) * (0.86 * riparian + 0.62 * damp_bench).min(0.88);

            // Highland Spruce / Fir Conifer (kind 6) clusters naturally on upland slopes, rocky hills,
            // and mixed woodland edges away from the low wet riverbank.
            let pine_patch = snoise(p * 0.012 + Vec2::new(-14.6, -9.8));
            let pine_upland = smoothstep(3.8, 16.5, h);
            let pine_edge = 1. - smoothstep(0.12, 0.46, grove);
            let pine_chance = smoothstep(
                -0.12,
                0.44,
                pine_patch + 0.36 * pine_upland + 0.20 * pine_edge - 0.58 * riparian,
            ) * 0.42;

            // Silver Birch (kind 3) clusters naturally along lighter slopes, woodland edges,
            // and riverbanks while keeping gnarled oak stands (kinds 0..=2) intact.
            let birch_patch = snoise(p * 0.014 + Vec2::new(-8.3, 5.2));
            let birch_edge = 1. - smoothstep(0.16, 0.48, grove);
            let birch_slope = smoothstep(4.5, 17., h);
            let birch_chance = smoothstep(
                -0.06,
                0.48,
                birch_patch + 0.20 * riparian + 0.22 * birch_edge + 0.14 * birch_slope,
            ) * 0.42;

            // Woodland Maple (kind 5) mixes into upland hillside groves and woodland margins.
            let maple_patch = snoise(p * 0.013 + Vec2::new(4.9, -11.6));
            let maple_upland = smoothstep(2.4, 13.5, h);
            let maple_margin = 1. - smoothstep(0.10, 0.44, grove);
            let maple_chance = smoothstep(
                -0.10,
                0.46,
                maple_patch + 0.28 * maple_upland + 0.22 * maple_margin - 0.42 * riparian,
            ) * 0.42;

            let choice = r(15.) + 0.23 * bank_group + 0.18 * riparian;
            let kind = if r(18.) < alder_chance {
                4
            } else if r(20.) < pine_chance {
                6
            } else if r(17.) < birch_chance {
                3
            } else if r(19.) < maple_chance {
                5
            } else if choice < 0.43 {
                0
            } else if choice < 0.84 {
                1
            } else {
                2
            };
            let tree_size = match kind {
                3 => size * 1.08,
                4 => size * 0.96,
                5 => size * 1.03,
                6 => size * 1.16,
                _ => size,
            };
            trees.push(
                Tree::new(
                    p,
                    tree_size,
                    r(8.) * std::f32::consts::TAU,
                    0.9 + 0.62 * r(9.),
                )
                .species(kind),
            );
            // Low bushy meadow shrubs & young saplings nestle around woodland margins and tree bases
            // so trunks feel anchored in living undergrowth.
            if r(10.) < 0.64 && p.distance_squared(Vec2::new(-58., 42.)) > 56. * 56. {
                let offset = 2.1 + 1.7 * r(21.);
                let q = p + Vec2::from_angle(r(11.) * 6.283185) * offset;
                let y = terrain_height(q);
                if y > 0.4 && puddle_depth(q, y) <= 0. {
                    let is_low_shrub = r(22.) < 0.58;
                    let (sub_scale, sub_breadth) = if is_low_shrub {
                        // Broad bushy undergrowth shrub (scale 0.22..0.38, breadth 1.50..1.80)
                        (0.22 + 0.16 * r(12.), 1.50 + 0.30 * r(14.))
                    } else {
                        (tree_size * (0.24 + 0.34 * r(12.)), 1.38 + 0.38 * r(14.))
                    };
                    let sapling_kind = if is_low_shrub {
                        // Lush leafy broadleaf bushes (alder / oak / maple) around trunk bases
                        let pick = r(16.);
                        if pick < 0.45 {
                            4
                        } else if pick < 0.78 {
                            1
                        } else {
                            5
                        }
                    } else {
                        match kind {
                            4 => {
                                if r(16.) < 0.78 {
                                    4
                                } else {
                                    3
                                }
                            }
                            6 => {
                                if r(16.) < 0.68 {
                                    6
                                } else {
                                    4
                                }
                            }
                            5 => {
                                if r(16.) < 0.72 {
                                    5
                                } else {
                                    1
                                }
                            }
                            3 => {
                                if r(16.) < 0.72 {
                                    3
                                } else {
                                    0
                                }
                            }
                            _ => {
                                if r(16.) > 0.84 {
                                    5
                                } else if r(16.) > 0.70 {
                                    3
                                } else if r(16.) > 0.50 {
                                    (kind + 1) % 3
                                } else {
                                    kind
                                }
                            }
                        }
                    };
                    trees.push(
                        Tree::new(q, sub_scale, r(13.) * 5., sub_breadth).species(sapling_kind),
                    );
                }
            }
        }
    }
    // Gate the overlook & grove with loose mixed oak, silver birch, woodland maple,
    // and framing Highland Spruce conifers + low meadow shrubs, leaving the river bend & peak open.
    for (i, (x, z, s, breadth, kind)) in [
        (-59., 28., 2.65, 1.18, 0),
        (-63.8, 25.4, 2.05, 1.18, 3),
        (-64.2, 30.2, 2.15, 1.18, 5),
        (-65.8, 24.8, 2.38, 1.08, 6), // Hero Highland Spruce behind-left in grove view (full 3D)
        (-55., 20., 1.65, 1.18, 3),
        (-54.5, 13.5, 2.55, 1.10, 6), // Left overlook & grove margin conifer (full 3D)
        (-41., 43., 2.9, 1.18, 1),
        (-37., 41., 2.25, 1.18, 3),
        (-37., 46., 1.2, 1.18, 2),
        (-45.2, 39.2, 2.05, 1.18, 5),
        (-35.2, 34.5, 2.52, 1.10, 6), // Right overlook margin conifer (full 3D, clears central vista)
        (-45.5, 5.5, 1.65, 1.18, 3),
        (-47.8, 12.2, 1.95, 1.18, 5),
        (-33., 17., 0.85, 1.18, 3),
        // Low bushy undergrowth shrubs anchoring foreground hero trunks in grove & overlook
        (-57.6, 26.6, 0.31, 1.65, 4),
        (-61.3, 29.4, 0.35, 1.72, 1),
        (-43.4, 41.2, 0.33, 1.68, 4),
        (-53.2, 15.8, 0.28, 1.60, 5),
    ]
    .into_iter()
    .enumerate()
    {
        let p = Vec2::new(x, z);
        if p.distance(origin) < STAND_RADIUS {
            trees.push(Tree::new(p, s, i as f32 * 2.4, breadth).species(kind));
        }
    }
    trees
}

fn mesh(pos: Vec<[f32; 3]>, colors: Vec<[f32; 4]>, uv: Vec<[f32; 2]>) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; pos.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}
fn branch_mesh((kind, bytes): (usize, &[u8])) -> Mesh {
    let mut pos = vec![];
    let mut colors = vec![];
    let mut normals = Vec::with_capacity(bytes.len() / 16);
    for v in bytes.chunks_exact(16) {
        let [x, y, z] =
            std::array::from_fn(|i| f32::from_le_bytes(v[4 * i..4 * i + 4].try_into().unwrap()));
        pos.push([x, y, z]);
        normals.push(std::array::from_fn::<_, 3, _>(|i| {
            (v[12 + i] as f32 - 128.) / 127.
        }));
        colors.push([
            v[15] as f32 / 255.,
            if v[15] == 0 { 0. } else { 1. },
            0.,
            kind as f32 + 1.,
        ]);
    }
    let uv = [[0., 0.], [1., 1.], [1., -1.]]
        .into_iter()
        .cycle()
        .take(pos.len())
        .collect();
    mesh(pos, colors, uv).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
}

fn distant(trees: &[Tree]) -> Mesh {
    let mut pos = Vec::with_capacity(trees.len() * 6);
    let mut colors = Vec::with_capacity(trees.len() * 6);
    let mut uv = Vec::with_capacity(trees.len() * 6);
    for t in trees {
        // Positions carry roots. Billboard expansion happens after CPU frustum culling.
        for [u, v] in [[0., 0.], [1., 0.], [1., 1.], [0., 0.], [1., 1.], [0., 1.]] {
            pos.push(t.base.to_array());
            colors.push([t.size, t.angle, t.breadth, -(t.kind as f32)]);
            uv.push([u, v]);
        }
    }
    mesh(pos, colors, uv)
}

#[derive(Resource)]
pub struct Woods {
    close: [Handle<Mesh>; 7],
    mat: Handle<Canopy>,
    distant: Option<Entity>,
    origin: Vec2,
    trees: Vec<Tree>,
    near: std::collections::HashMap<usize, Entity>,
    enabled: bool,
    pub shade: Handle<Image>,
}
pub fn init(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    assets: Res<AssetServer>,
    state: Res<SceneState>,
    mut mats: ResMut<Assets<Canopy>>,
    mut terrain: ResMut<Assets<DownsTerrainMat>>,
    mut water: ResMut<Assets<DownsWaterMat>>,
    mut rings: Query<&mut grass::GrassRing>,
) {
    let shade = images.add(Image::new_fill(
        Extent3d {
            width: 1024,
            height: 1024,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    ));
    for (_, m) in terrain.iter_mut() {
        m.woods = shade.clone();
    }
    for (_, m) in water.iter_mut() {
        m.woods = shade.clone();
    }
    for mut r in &mut rings {
        r.woods = shade.clone();
    }
    let mat = mats.add(Canopy {
        sun: Vec4::Y,
        sky: Vec4::ZERO,
        atlas: assets
            .load_with_settings("copse.png", |s: &mut ImageLoaderSettings| s.is_srgb = false),
        clouds: state._clouds.clone(),
        bark: load_repeating(&assets, "bark_brown_02.png"),
        birch_bark: load_repeating(&assets, "birch_bark.png"),
        alder_bark: load_repeating(&assets, "alder_bark.png"),
        maple_bark: load_repeating(&assets, "maple_bark.png"),
        pine_bark: load_repeating(&assets, "pine_bark.png"),
    });
    c.insert_resource(Woods {
        close: [
            (0, include_bytes!("../../assets/copse.mesh").as_slice()),
            (
                1,
                include_bytes!("../../assets/copse_spreading.mesh").as_slice(),
            ),
            (
                2,
                include_bytes!("../../assets/copse_leaning.mesh").as_slice(),
            ),
            (3, include_bytes!("../../assets/birch.mesh").as_slice()),
            (4, include_bytes!("../../assets/alder.mesh").as_slice()),
            (5, include_bytes!("../../assets/maple.mesh").as_slice()),
            (6, include_bytes!("../../assets/pine.mesh").as_slice()),
        ]
        .map(|tree| meshes.add(branch_mesh(tree))),
        mat,
        distant: None,
        origin: Vec2::splat(f32::INFINITY),
        trees: vec![],
        near: default(),
        enabled: !std::env::args().any(|a| a == "--open"),
        shade,
    });
}

// A metre per texel, RGBA stores projected shade, canopy height, cover and zero.
// Strictly bounded inside visible billboard range (<= 418 m from eye, fading smoothly across 350..418 m)
// so dark shade blotches never appear on bare treeless ground from high altitude (BUG-01C).
fn canopy_map(trees: &[Tree], data: &mut [u8], golden: bool, eye: Vec2) {
    data.fill(0);
    for t in trees {
        let d_eye = t.base.xz().distance(eye);
        if d_eye >= SHADE_MAX_RADIUS {
            continue;
        }
        let vis_fade = 1.0 - smoothstep(SHADE_FADE_START, SHADE_MAX_RADIUS, d_eye);
        if vis_fade <= 0.005 {
            continue;
        }
        let radius = [1.54, 1.86, 1.74, 1.42, 1.76, 1.82, 1.48][t.kind] * t.size * t.breadth;
        let shade_mul = match t.kind {
            3 => 0.78,
            4 => 1.10,
            5 => 0.98,
            6 => 1.14,
            _ => 1.04,
        } * vis_fade;
        let shift = if golden {
            Vec2::new(-6., 7.)
        } else {
            Vec2::new(-3.6, 3.)
        };
        for (k, centre) in [t.base.xz() + shift * t.size, t.base.xz()]
            .into_iter()
            .enumerate()
        {
            let r = (radius * 1.20).ceil() as i32;
            for z in -r..=r {
                for x in -r..=r {
                    let p = centre.floor().as_ivec2() + IVec2::new(x, z);
                    let q = p.as_vec2() + 0.5;
                    let d = q.distance_squared(centre) / (radius * radius);
                    if d > 1.44 {
                        continue;
                    }
                    let i = ((p.y.rem_euclid(1024) * 1024 + p.x.rem_euclid(1024)) * 4) as usize;
                    let d = d.sqrt();
                    let edge = hash21(q + Vec2::splat(t.angle)) - 0.5;
                    if k == 0 {
                        // Crisp dappled canopy shadow with broken branch-tip sun shafts.
                        let pattern = (1. - smoothstep(0.24, 1.08, d + edge * 0.29))
                            * (0.82 + edge * 0.44)
                            * shade_mul;
                        data[i] = data[i].max((pattern.min(1.0) * 255.) as u8);
                    } else {
                        let cover = (1. - smoothstep(0.16, 1.06, d + edge * 0.19)) * shade_mul;
                        let height = (t.size * 4.6 / 20.).min(1.)
                            * (1. - smoothstep(0.36, 1.06, d))
                            * vis_fade;
                        data[i + 1] = data[i + 1].max((height.min(1.0) * 255.) as u8);
                        data[i + 2] = data[i + 2].max((cover.min(1.0) * 255.) as u8);
                    }
                }
            }
        }
    }
}

pub fn update(
    mut c: Commands,
    mut w: ResMut<Woods>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    cam: Single<&Transform, With<DownsCamera>>,
    state: Res<SceneState>,
    mut last: Local<bool>,
    mut last_shade_eye: Local<Option<Vec2>>,
) {
    if !w.enabled {
        return;
    }
    let eye = cam.translation.xz();
    let origin = (eye / 56.).round() * 56.;
    let moved = w.origin != origin;
    if moved {
        w.origin = origin;
        for (_, e) in w.near.drain() {
            c.entity(e).despawn();
        }
        if let Some(e) = w.distant.take() {
            c.entity(e).despawn();
        }
        w.trees = stands(origin);
        if super::deck_study::enabled() {
            for (x,z,size,angle,kind) in [
                (-94.,357.,2.1,0.2,1),(-98.,354.,1.65,2.4,2),
                (-107.,348.,2.4,0.9,6),(-116.,348.,1.74,1.3,0),
                (-88.,355.,1.57,3.4,6),(-81.,351.,2.32,1.5,1),
                (-77.,348.,1.95,1.6,0),(-72.,344.,1.7,2.3,6),
                (-65.,339.,1.93,0.2,2),(-56.,334.,2.32,1.4,1),
            ] {
                w.trees.push(Tree::new(Vec2::new(x,z),size,angle,1.12).species(kind));
            }
        }
        w.distant = Some(
            c.spawn((
                Mesh3d(meshes.add(distant(&w.trees))),
                MeshMaterial3d(w.mat.clone()),
                NotShadowCaster,
                bevy::camera::visibility::NoFrustumCulling,
            ))
            .id(),
        );
    }
    // Keep canopy shade map tightly aligned with the eye so max drift (14 m) + 418 m = 432 m < 435 m billboard cutoff.
    let shade_drifted = last_shade_eye.is_none_or(|prev| prev.distance_squared(eye) > 14.0 * 14.0);
    if moved || *last != state.golden_hour || shade_drifted {
        *last = state.golden_hour;
        *last_shade_eye = Some(eye);
        if let Some(data) = images.get_mut(&w.shade).and_then(|im| im.data.as_mut()) {
            canopy_map(&w.trees, data, *last, eye);
        }
    }
    let w = &mut *w;
    for (i, t) in w.trees.iter().enumerate() {
        let dist = t.base.xz().distance_squared(eye);
        // Keep a metre in reserve beyond the 26-34 m shader transition.
        if dist < CLOSE_TREE_RADIUS * CLOSE_TREE_RADIUS {
            w.near.entry(i).or_insert_with(|| {
                c.spawn((
                    Mesh3d(w.close[t.kind].clone()),
                    MeshMaterial3d(w.mat.clone()),
                    NotShadowCaster,
                    Transform::from_translation(t.base)
                        .with_scale(Vec3::new(t.breadth, 1., t.breadth) * t.size)
                        .with_rotation(Quat::from_rotation_y(t.angle)),
                ))
                .id()
            });
        } else if let Some(e) = w.near.remove(&i) {
            c.entity(e).despawn();
        }
    }
}

// Substep the longest sprint frame to avoid crossing narrow saplings.
fn slide(mut p: Vec2, motion: Vec2, trees: impl Iterator<Item = Tree> + Clone) -> Vec2 {
    let steps = (motion.length() / 0.12).ceil() as usize;
    for _ in 0..steps {
        let mut q = p + motion / steps as f32;
        for t in trees.clone() {
            let root = t.base.xz();
            let trunk_mul = [1.0, 1.0, 1.0, 0.80, 1.04, 0.92, 0.96][t.kind];
            let radius = (0.27 + 0.085 * t.size * t.breadth) * trunk_mul;
            let delta = q - root;
            if delta.length_squared() < radius * radius {
                let normal = delta.try_normalize().unwrap_or(Vec2::X);
                q = root + normal * radius;
            }
        }
        p = q;
    }
    p
}

impl Woods {
    pub(super) fn planting(&self) -> impl Iterator<Item = (Vec3, f32, f32)> + '_ {
        self.trees.iter().map(|t| (t.base, t.size, t.breadth))
    }

    pub fn walk(&self, p: Vec2, motion: Vec2) -> Vec2 {
        slide(p, motion, self.near.keys().map(|&i| self.trees[i]))
    }
}

#[test]
fn sprint_stops_at_trunk_and_glancing_steps_slide() {
    let tree = Tree::new(Vec2::ZERO, 1., 0., 1.);
    let step = |p| slide(p, Vec2::new(0.8, 0.), std::iter::once(tree));
    assert!(step(Vec2::new(-0.5, 0.)).x < -0.35);
    assert!(step(Vec2::new(-0.5, 0.29)).y > 0.3);
    assert!(step(Vec2::new(-0.5, 0.6)).distance(Vec2::new(0.3, 0.6)) < 0.0001);
}

#[test]
fn shadow_and_reflection_move_independently() {
    let t = Tree::new(Vec2::new(-2., 1.), 2., 0., 1.);
    let mut map = vec![0; 1024 * 1024 * 4];
    canopy_map(&[t], &mut map, false, Vec2::ZERO);
    let noon = map.clone();
    canopy_map(&[t], &mut map, true, Vec2::ZERO);
    assert!(map.chunks_exact(4).any(|v| v[1] > 0 && v[2] > 0));
    assert!(
        noon.chunks_exact(4)
            .zip(map.chunks_exact(4))
            .all(|(a, b)| a[1..] == b[1..] && b[3] == 0)
    );
    assert!(noon != map);
}

#[test]
fn canopy_map_excludes_trees_beyond_visible_billboard_radius() {
    // BUG-01C guard: trees past SHADE_MAX_RADIUS (418 m) must never stamp dark blotches on bare ground.
    let far_tree = Tree::new(Vec2::new(430.0, 0.0), 2.5, 0., 1.).species(6);
    let mut map = vec![0; 1024 * 1024 * 4];
    canopy_map(&[far_tree], &mut map, false, Vec2::ZERO);
    assert!(
        map.iter().all(|&b| b == 0),
        "expected zero canopy shade beyond visible billboard distance"
    );
}

#[test]
fn world_locked_stands() {
    let a = stands(Vec2::ZERO);
    let b = stands(Vec2::new(56., 0.));
    assert!(a.len() > 200);
    assert!(
        (0..7).all(|kind| a.iter().any(|t| t.kind == kind)),
        "expected all 7 species (0..7) to spawn"
    );

    let birch_count = a.iter().filter(|t| t.kind == 3).count();
    let alder_count = a.iter().filter(|t| t.kind == 4).count();
    let maple_count = a.iter().filter(|t| t.kind == 5).count();
    let pine_count = a.iter().filter(|t| t.kind == 6).count();
    let birch_share = birch_count as f32 / a.len() as f32;
    let alder_share = alder_count as f32 / a.len() as f32;
    let maple_share = maple_count as f32 / a.len() as f32;
    let pine_share = pine_count as f32 / a.len() as f32;
    assert!(
        (0.05..=0.45).contains(&birch_share),
        "unexpected birch share {birch_share:.2} ({birch_count}/{})",
        a.len()
    );
    assert!(
        (0.03..=0.42).contains(&alder_share),
        "unexpected alder share {alder_share:.2} ({alder_count}/{})",
        a.len()
    );
    assert!(
        (0.05..=0.40).contains(&maple_share),
        "unexpected maple share {maple_share:.2} ({maple_count}/{})",
        a.len()
    );
    assert!(
        (0.05..=0.38).contains(&pine_share),
        "unexpected conifer share {pine_share:.2} ({pine_count}/{})",
        a.len()
    );

    // Riparian Streamside Alder (kind = 4) must strongly prefer riverbanks over upland stands
    // (excluding low undergrowth shrubs spawned beneath upland tree bases).
    let bank_dist = |t: &Tree| (t.base.x - river_center(t.base.z)).abs() - river_half_width(t.base.z);
    let mean_bank = |kind_pred: &dyn Fn(&Tree) -> bool| -> f32 {
        let mut sum = 0.0f32;
        let mut n = 0usize;
        for t in a.iter().filter(|t| kind_pred(t)) {
            sum += bank_dist(t);
            n += 1;
        }
        sum / n.max(1) as f32
    };
    let alder_bank = mean_bank(&|t| t.kind == 4 && t.size > 0.6);
    let maple_bank = mean_bank(&|t| t.kind == 5 && t.size > 0.6);
    let pine_bank = mean_bank(&|t| t.kind == 6 && t.size > 0.6);
    let oak_bank = mean_bank(&|t| t.kind <= 2 && t.size > 0.6);
    assert!(
        alder_bank < 26.0
            && alder_bank < oak_bank * 0.45
            && alder_bank < maple_bank * 0.45
            && alder_bank < pine_bank * 0.45,
        "expected riparian alder near riverbanks: alder={alder_bank:.1}m, oak={oak_bank:.1}m, maple={maple_bank:.1}m, pine={pine_bank:.1}m"
    );

    // Verify trunk collision handles all 7 species accurately.
    for kind in 0..7 {
        let tree = Tree::new(Vec2::ZERO, 1.5, 0., 1.).species(kind);
        let stepped = slide(Vec2::new(-0.7, 0.), Vec2::new(1.1, 0.), std::iter::once(tree));
        assert!(
            stepped.x < -0.25,
            "species {kind} trunk collision failed: stepped.x={}",
            stepped.x
        );
    }

    for t in a.iter().filter(|t| t.base.length() < 155.) {
        assert!(b.contains(t));
        assert!(terrain_height(t.base.xz()) > 0.);
    }
}
