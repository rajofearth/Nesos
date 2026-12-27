//! Six woodland trees (three Poly Haven CC0 oaks + Silver Birch + Streamside Alder + Woodland Maple).
//! Near meshes and far views share root and crown shape.
use super::*;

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
        // Larger forked canopies and slender birches need less horizontal scaling;
        // alder keeps a lush rounded riverbank crown and maple spreads broadly.
        self.breadth *= [1., 0.91, 0.9, 0.86, 0.94, 0.98][kind];
        self
    }
}

fn stands(origin: Vec2) -> Vec<Tree> {
    let mut trees = Vec::with_capacity(8000);
    // Break the valley into broad stands with gaps across pasture and the floodplain.
    for iz in -72..=72 {
        for ix in -72..=72 {
            let cell = origin / 7. + Vec2::new(ix as f32, iz as f32);
            let r = |n: f32| hash21(cell + Vec2::new(n, 37. - n));
            let p = cell * 7. + Vec2::new(r(3.), r(4.)) * 5.8;
            if p.distance_squared(origin) > 490. * 490.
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

            // Silver Birch (kind 3) clusters naturally along lighter slopes, woodland edges,
            // and riverbanks while keeping gnarled oak stands (kinds 0..=2) intact.
            let birch_patch = snoise(p * 0.014 + Vec2::new(-8.3, 5.2));
            let birch_edge = 1. - smoothstep(0.16, 0.48, grove);
            let birch_slope = smoothstep(4.5, 17., h);
            let birch_chance = smoothstep(
                -0.06,
                0.48,
                birch_patch + 0.20 * riparian + 0.22 * birch_edge + 0.14 * birch_slope,
            ) * 0.46;

            // Woodland Maple (kind 5) mixes into upland hillside groves and woodland margins.
            let maple_patch = snoise(p * 0.013 + Vec2::new(4.9, -11.6));
            let maple_upland = smoothstep(2.4, 13.5, h);
            let maple_margin = 1. - smoothstep(0.10, 0.44, grove);
            let maple_chance = smoothstep(
                -0.10,
                0.46,
                maple_patch + 0.28 * maple_upland + 0.22 * maple_margin - 0.42 * riparian,
            ) * 0.46;

            let choice = r(15.) + 0.23 * bank_group + 0.18 * riparian;
            let kind = if r(18.) < alder_chance {
                4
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
            // Lower, younger trees at the woodland margin hide the repeated bare trunks.
            if r(10.) < 0.57 && p.distance_squared(Vec2::new(-58., 42.)) > 62. * 62. {
                let q = p + Vec2::from_angle(r(11.) * 6.283185) * 3.5;
                let y = terrain_height(q);
                if y > 0.4 && puddle_depth(q, y) <= 0. {
                    let sapling_kind = match kind {
                        4 => {
                            if r(16.) < 0.78 {
                                4
                            } else {
                                3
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
                    };
                    trees.push(
                        Tree::new(
                            q,
                            tree_size * (0.24 + 0.38 * r(12.)),
                            r(13.) * 5.,
                            1.4 + 0.4 * r(14.),
                        )
                        .species(sapling_kind),
                    );
                }
            }
        }
    }
    // Gate the overlook with loose mixed oak, silver birch & woodland maple groups,
    // leaving the river bend in view.
    for (i, (x, z, s, kind)) in [
        (-59., 28., 2.65, 0),
        (-63.8, 25.4, 2.05, 3),
        (-64.2, 30.2, 2.15, 5),
        (-55., 20., 1.65, 3),
        (-41., 43., 2.9, 1),
        (-37., 41., 2.25, 3),
        (-37., 46., 1.2, 2),
        (-45.2, 39.2, 2.05, 5),
        (-45.5, 5.5, 1.65, 3),
        (-47.8, 12.2, 1.95, 5),
        (-33., 17., 0.85, 3),
    ]
    .into_iter()
    .enumerate()
    {
        let p = Vec2::new(x, z);
        if p.distance(origin) < 490. {
            trees.push(Tree::new(p, s, i as f32 * 2.4, 1.18).species(kind));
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
    close: [Handle<Mesh>; 6],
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
fn canopy_map(trees: &[Tree], data: &mut [u8], golden: bool) {
    data.fill(0);
    for t in trees {
        let radius = [1.54, 1.86, 1.74, 1.42, 1.76, 1.82][t.kind] * t.size * t.breadth;
        let shade_mul = match t.kind {
            3 => 0.76,
            4 => 1.08,
            5 => 0.96,
            _ => 1.0,
        };
        let shift = if golden {
            Vec2::new(-6., 7.)
        } else {
            Vec2::new(-3.6, 3.)
        };
        for (k, centre) in [t.base.xz() + shift * t.size, t.base.xz()]
            .into_iter()
            .enumerate()
        {
            let r = (radius * 1.22).ceil() as i32;
            for z in -r..=r {
                for x in -r..=r {
                    let p = centre.floor().as_ivec2() + IVec2::new(x, z);
                    let q = p.as_vec2() + 0.5;
                    let d = q.distance_squared(centre) / (radius * radius);
                    if d > 1.48 {
                        continue;
                    }
                    let i = ((p.y.rem_euclid(1024) * 1024 + p.x.rem_euclid(1024)) * 4) as usize;
                    let d = d.sqrt();
                    let edge = hash21(q + Vec2::splat(t.angle)) - 0.5;
                    if k == 0 {
                        // Broken edges and gaps at branch tips let shafts reach the ground.
                        let pattern = (1. - smoothstep(0.28, 1.12, d + edge * 0.27))
                            * (0.78 + edge * 0.41)
                            * shade_mul;
                        data[i] = data[i].max((pattern * 255.) as u8);
                    } else {
                        let cover = (1. - smoothstep(0.18, 1.1, d + edge * 0.17)) * shade_mul;
                        let height = (t.size * 4.5 / 20.).min(1.) * (1. - smoothstep(0.38, 1.1, d));
                        data[i + 1] = data[i + 1].max((height * 255.) as u8);
                        data[i + 2] = data[i + 2].max((cover * 255.) as u8);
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
    if moved || *last != state.golden_hour {
        *last = state.golden_hour;
        if let Some(data) = images.get_mut(&w.shade).and_then(|im| im.data.as_mut()) {
            canopy_map(&w.trees, data, *last);
        }
    }
    let w = &mut *w;
    for (i, t) in w.trees.iter().enumerate() {
        let dist = t.base.xz().distance_squared(eye);
        // Keep a metre in reserve beyond the shader transition.
        if dist < 22. * 22. {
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
            let trunk_mul = [1.0, 1.0, 1.0, 0.80, 1.04, 0.92][t.kind];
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
    canopy_map(&[t], &mut map, false);
    let noon = map.clone();
    canopy_map(&[t], &mut map, true);
    assert!(map.chunks_exact(4).any(|v| v[1] > 0 && v[2] > 0));
    assert!(
        noon.chunks_exact(4)
            .zip(map.chunks_exact(4))
            .all(|(a, b)| a[1..] == b[1..] && b[3] == 0)
    );
    assert!(noon != map);
}
#[test]
fn world_locked_stands() {
    let a = stands(Vec2::ZERO);
    let b = stands(Vec2::new(56., 0.));
    assert!(a.len() > 200);
    assert!(
        (0..6).all(|kind| a.iter().any(|t| t.kind == kind)),
        "expected all 6 species (0..6) to spawn"
    );

    let birch_count = a.iter().filter(|t| t.kind == 3).count();
    let alder_count = a.iter().filter(|t| t.kind == 4).count();
    let maple_count = a.iter().filter(|t| t.kind == 5).count();
    let birch_share = birch_count as f32 / a.len() as f32;
    let alder_share = alder_count as f32 / a.len() as f32;
    let maple_share = maple_count as f32 / a.len() as f32;
    assert!(
        (0.08..=0.45).contains(&birch_share),
        "unexpected birch share {birch_share:.2} ({birch_count}/{})",
        a.len()
    );
    assert!(
        (0.03..=0.35).contains(&alder_share),
        "unexpected alder share {alder_share:.2} ({alder_count}/{})",
        a.len()
    );
    assert!(
        (0.08..=0.40).contains(&maple_share),
        "unexpected maple share {maple_share:.2} ({maple_count}/{})",
        a.len()
    );

    // Riparian Streamside Alder (kind = 4) must strongly prefer riverbanks over upland stands.
    let bank_dist = |t: &Tree| (t.base.x - river_center(t.base.z)).abs() - river_half_width(t.base.z);
    let mean_bank = |kind_pred: &dyn Fn(usize) -> bool| -> f32 {
        let mut sum = 0.0f32;
        let mut n = 0usize;
        for t in a.iter().filter(|t| kind_pred(t.kind)) {
            sum += bank_dist(t);
            n += 1;
        }
        sum / n.max(1) as f32
    };
    let alder_bank = mean_bank(&|k| k == 4);
    let maple_bank = mean_bank(&|k| k == 5);
    let oak_bank = mean_bank(&|k| k <= 2);
    assert!(
        alder_bank < 26.0 && alder_bank < oak_bank * 0.45 && alder_bank < maple_bank * 0.45,
        "expected riparian alder near riverbanks: alder={alder_bank:.1}m, oak={oak_bank:.1}m, maple={maple_bank:.1}m"
    );

    // Verify trunk collision handles all 6 species accurately.
    for kind in 0..6 {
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
