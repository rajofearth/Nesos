//! Mega-scale rolling grassland scene:
//! Smooth long-wavelength hills, sweeping distant highland mountain ranges (0.5-6.8 km),
//! wide meandering river, reflective rain puddles, pre-baked local height/clump field,
//! 6-species GPU-instanced opaque meadow flora, and live 2D spatial wind simulation.

pub mod field;
pub mod grass;
pub mod quality;
pub mod river_life;
pub mod understory;
pub mod weather;
pub mod wildlife;
pub mod wind;
pub mod woods;

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    input::mouse::AccumulatedMouseMotion,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::{
        render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
        view::{
            ColorGrading,
            screenshot::{Screenshot, save_to_disk},
        },
    },
    shader::ShaderRef,
    window::{CursorGrabMode, CursorOptions},
};

/// Shared IEEE-754 float32 -> float16 bit conversion (used by `field.rs` and `wind.rs`).
#[inline]
pub fn f32_to_f16_bits(val: f32) -> u16 {
    let bits = val.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mant = bits & 0x007f_ffff;
    if exp <= 0 {
        sign
    } else if exp >= 31 {
        sign | 0x7c00
    } else {
        sign | ((exp as u16) << 10) | ((mant >> 13) as u16)
    }
}

#[inline]
fn fract_gl(x: f32) -> f32 {
    x - x.floor()
}

#[inline]
fn hash21(p: Vec2) -> f32 {
    // Exact WGSL fract(x) = x - floor(x) (Rust/glam .fract() uses trunc(), which broke negative X/Z heights!).
    let q = Vec2::new(fract_gl(p.x * 127.1), fract_gl(p.y * 311.7));
    let d = q.dot(q + Vec2::splat(34.345));
    fract_gl(d * (q.x + q.y))
}

#[inline]
fn snoise(p: Vec2) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash21(i);
    let b = hash21(i + Vec2::new(1.0, 0.0));
    let c = hash21(i + Vec2::new(0.0, 1.0));
    let d = hash21(i + Vec2::new(1.0, 1.0));
    let lo = a + (b - a) * u.x;
    let hi = c + (d - c) * u.x;
    (lo + (hi - lo) * u.y) * 2.0 - 1.0
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn river_center(z: f32) -> f32 {
    44.0 * (z * 0.0068 + 0.35).sin() + 19.0 * (z * 0.0155 - 0.8).sin()
}

#[inline]
pub fn river_half_width(z: f32) -> f32 {
    14.0 + 4.2 * (z * 0.011 + 1.2).sin()
}

/// Exact Rust mirror of `terrain_height` in `downs_terrain.wgsl` and `downs_water.wgsl`.
pub fn terrain_height(p: Vec2) -> f32 {
    let warp = Vec2::new(
        snoise(p * 0.0028 + Vec2::new(3.1, 7.4)),
        snoise(p * 0.0028 + Vec2::new(19.7, 11.2)),
    ) * 62.0;
    let q = p + warp;
    let mut h = 21.0 * snoise(q * 0.0036)
        + 8.5 * snoise(q * 0.0082 + Vec2::new(7.3, -5.1))
        + 2.4 * snoise(q * 0.0165 + Vec2::new(-4.1, 9.2));
    h += 13.5;

    let rx = river_center(p.y);
    let rw = river_half_width(p.y);
    let dx = (p.x - rx).abs();
    let valley = smoothstep(rw * 1.15, rw + 88.0, dx);
    let channel = smoothstep(rw * 0.58, rw * 1.22, dx);
    let bed_depth = -2.2 - 0.65 * (1.0 - smoothstep(0.0, rw * 0.65, dx));
    let floodplain = 1.05 + 0.45 * snoise(p * 0.016 + Vec2::new(2.4, -3.1));
    let upland = floodplain.lerp(h.max(2.2), valley * valley);
    let mut y = bed_depth.lerp(upland, channel);

    let bench = smoothstep(rw * 1.35, rw * 2.0, dx) * (1.0 - smoothstep(1.6, 5.8, y));
    let puddle_n = snoise(p * 0.042 + Vec2::new(31.4, -14.8));
    let puddle_dip = smoothstep(0.24, 0.72, puddle_n) * bench;
    y -= puddle_dip * 0.72;
    y
}

/// Signed puddle water depth (>0 inside standing rainwater, <0 dry).
pub fn puddle_depth(p: Vec2, y: f32) -> f32 {
    let rx = river_center(p.y);
    let rw = river_half_width(p.y);
    let dx = (p.x - rx).abs();
    let bench = smoothstep(rw * 1.30, rw * 1.95, dx) * (1.0 - smoothstep(rw + 62.0, rw + 86.0, dx));
    let pn = snoise(p * 0.042 + Vec2::new(31.4, -14.8));
    let basin = smoothstep(0.28, 0.68, pn) * bench;
    if basin < 0.01 {
        return -1.0;
    }
    let level = 0.88 + 0.16 * snoise(p * 0.012 + Vec2::new(5.0, 9.0));
    (level - y) * basin
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct DownsTerrainMat {
    #[texture(12)]
    pub sky_radiance: Handle<Image>,
    #[uniform(0)]
    pub lighting: Vec4,
    #[uniform(1)]
    pub sky_state: Vec4,
    #[uniform(2)]
    pub focus: Vec4,
    #[texture(3)]
    #[sampler(4)]
    pub clouds: Handle<Image>,
    #[texture(5)]
    pub pebbles: Handle<Image>,
    #[texture(6)]
    pub turf: Handle<Image>,
    #[texture(7)]
    pub wind: Handle<Image>,
    #[texture(8)]
    pub soil: Handle<Image>,
    #[texture(9)]
    pub litter: Handle<Image>,
    #[texture(10)]
    pub clump: Handle<Image>,
    #[texture(11)]
    pub woods: Handle<Image>,
}
impl Material for DownsTerrainMat {
    fn vertex_shader() -> ShaderRef {
        "downs_terrain.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "downs_terrain.wgsl".into()
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct DownsMountainsMat {
    #[uniform(0)]
    pub lighting: Vec4,
    #[uniform(1)]
    pub sky_state: Vec4,
    #[uniform(2)]
    pub focus: Vec4,
    #[texture(3)]
    #[sampler(4)]
    pub clouds: Handle<Image>,
}
impl Material for DownsMountainsMat {
    fn vertex_shader() -> ShaderRef {
        "downs_mountains.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "downs_mountains.wgsl".into()
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        desc: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        desc.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct DownsWaterMat {
    #[texture(12)]
    pub sky_radiance: Handle<Image>,
    #[uniform(0)]
    pub lighting: Vec4,
    #[uniform(1)]
    pub sky_state: Vec4,
    #[uniform(2)]
    pub focus: Vec4,
    #[texture(3)]
    #[sampler(4)]
    pub clouds: Handle<Image>,
    #[texture(5)]
    pub pebbles: Handle<Image>,
    #[texture(6)]
    pub woods: Handle<Image>,
    #[uniform(7)]
    pub ripple_info: Vec4,
    #[texture(8)]
    pub ripples: Handle<Image>,
    #[uniform(9)]
    pub boulders: [Vec4; river_life::MAX_WATER_BOULDERS],
}
impl Material for DownsWaterMat {
    fn vertex_shader() -> ShaderRef {
        "downs_water.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "downs_water.wgsl".into()
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct DownsSkyMat {
    #[texture(12)]
    pub sky_radiance: Handle<Image>,
    #[uniform(0)]
    pub lighting: Vec4,
    #[uniform(1)]
    pub sky_state: Vec4,
    #[texture(2)]
    #[sampler(3)]
    pub clouds: Handle<Image>,
}
impl Material for DownsSkyMat {
    fn fragment_shader() -> ShaderRef {
        "downs_sky.wgsl".into()
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        desc: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        desc.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Component)]
pub struct DownsCamera;
#[derive(Component)]
pub struct FollowSky;
#[derive(Component)]
pub struct HudText;

#[derive(Resource)]
pub struct SceneState {
    pub _clouds: Handle<Image>,
    pub drift: Vec2,
    pub golden_hour: bool,
    pub trail: [Vec4; 4],
    pub trail_idx: usize,
    pub last_step: Vec2,
    pub smoke: bool,
    traverse: bool,
    frame_times: Vec<f32>,
    pub fps_frames: u32,
    pub fps_last: f64,
    pub fps: f64,
    pub samples: u32,
    pub hud_expanded: bool,
}

fn build_unit_grid(n: usize) -> Mesh {
    let mut pos = Vec::with_capacity((n + 1) * (n + 1));
    let mut idx = Vec::with_capacity(n * n * 6);
    for j in 0..=n {
        let z = (j as f32 / n as f32) * 2.0 - 1.0;
        for i in 0..=n {
            let x = (i as f32 / n as f32) * 2.0 - 1.0;
            pos.push([x, 0.0, z]);
        }
    }
    for j in 0..n {
        for i in 0..n {
            let a = (j * (n + 1) + i) as u32;
            let b = a + (n + 1) as u32;
            idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_indices(Indices::U32(idx))
}

/// Radial polar ring mesh (angular segments x exponential radial rings) for the 0.5-6.8 km mountain backdrop.
fn build_mountain_ring(ang_segs: usize, rad_rings: usize) -> Mesh {
    let mut pos = Vec::with_capacity((ang_segs + 1) * (rad_rings + 1));
    let mut idx = Vec::with_capacity(ang_segs * rad_rings * 6);
    for r in 0..=rad_rings {
        let rt = r as f32 / rad_rings as f32;
        for a in 0..=ang_segs {
            let ang = a as f32 / ang_segs as f32 * std::f32::consts::TAU;
            pos.push([ang, rt, 0.0]);
        }
    }
    let stride = (ang_segs + 1) as u32;
    for r in 0..rad_rings as u32 {
        for a in 0..ang_segs as u32 {
            let i0 = r * stride + a;
            let i1 = i0 + 1;
            let j0 = i0 + stride;
            let j1 = j0 + 1;
            idx.extend([i0, j0, i1, i1, j0, j1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_indices(Indices::U32(idx))
}

fn make_cloud_map(images: &mut Assets<Image>) -> Handle<Image> {
    const N: u32 = 512;
    let periodic = |uv: Vec2| -> f32 {
        let mut value = 0.0;
        for (period, weight) in [(6i32, 0.53f32), (12, 0.27), (24, 0.13), (48, 0.07)] {
            let p = uv * period as f32;
            let i = p.floor().as_ivec2();
            let f = p - p.floor();
            let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
            let sample = |x: i32, y: i32| {
                let q = (i + IVec2::new(x, y)).rem_euclid(IVec2::splat(period));
                let mut n =
                    (q.x as u32).wrapping_mul(374761393) ^ (q.y as u32).wrapping_mul(668265263);
                n = (n ^ (n >> 13)).wrapping_mul(1274126177);
                (n ^ (n >> 16)) as f32 / 2147483648.0 - 1.0
            };
            value += weight
                * sample(0, 0)
                    .lerp(sample(1, 0), u.x)
                    .lerp(sample(0, 1).lerp(sample(1, 1), u.x), u.y);
        }
        (0.5 + value * 0.5).clamp(0.0, 1.0)
    };
    let data = (0..N * N)
        .map(|i| {
            let uv = (UVec2::new(i % N, i / N).as_vec2() + 0.5) / N as f32;
            (periodic(uv) * 255.0).round() as u8
        })
        .collect();
    let mut img = Image::new(
        Extent3d {
            width: N,
            height: N,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    images.add(img)
}

fn load_repeating(assets: &AssetServer, path: &'static str) -> Handle<Image> {
    assets.load_with_settings(path, |s: &mut ImageLoaderSettings| {
        s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
    })
}

pub fn overlook_view() -> Transform {
    let p = Vec2::new(-58.0, 42.0);
    let y = terrain_height(p) + 2.0;
    let target = Vec2::new(18.0, -52.0);
    let ty = terrain_height(target).max(0.0) - 0.5;
    Transform::from_xyz(p.x, y, p.y).looking_at(Vec3::new(target.x, ty, target.y), Vec3::Y)
}

pub fn river_bank_view() -> Transform {
    let z = -8.0;
    let x = river_center(z) - river_half_width(z) - 6.5;
    let y = terrain_height(Vec2::new(x, z)).max(0.5) + 1.65;
    let tz = z - 55.0;
    let tx = river_center(tz) + 2.0;
    Transform::from_xyz(x, y, z).looking_at(Vec3::new(tx, 0.5, tz), Vec3::Y)
}

pub fn wide_ridge_view() -> Transform {
    let p = Vec2::new(-94.0, 68.0);
    let y = terrain_height(p) + 2.8;
    let target = Vec2::new(22.0, -45.0);
    let ty = terrain_height(target).max(0.0) + 1.0;
    Transform::from_xyz(p.x, y, p.y).looking_at(Vec3::new(target.x, ty, target.y), Vec3::Y)
}

fn woodland_floor() -> Transform {
    let p = Vec2::new(-56.1, 31.7);
    Transform::from_xyz(p.x, terrain_height(p) + 1.27, p.y).looking_at(
        Vec3::new(-58.0, terrain_height(Vec2::new(-59., 28.)) + 0.89, 27.5),
        Vec3::Y,
    )
}

fn grove_view() -> Transform {
    let p = Vec2::new(-54., 34.);
    Transform::from_xyz(p.x, terrain_height(p) + 1.7, p.y).looking_at(
        Vec3::new(-59., terrain_height(Vec2::new(-59., 28.)) + 3.5, 28.),
        Vec3::Y,
    )
}
pub fn lookdown_view() -> Transform {
    let p = Vec2::new(-54.0, 38.0);
    let y = terrain_height(p) + 1.75;
    let target = p + Vec2::new(2.2, -2.4);
    let ty = terrain_height(target) - 0.15;
    Transform::from_xyz(p.x, y, p.y).looking_at(Vec3::new(target.x, ty, target.y), Vec3::Y)
}

#[allow(clippy::too_many_arguments)]
pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut terrain_mats: ResMut<Assets<DownsTerrainMat>>,
    mut mountain_mats: ResMut<Assets<DownsMountainsMat>>,
    mut water_mats: ResMut<Assets<DownsWaterMat>>,
    mut sky_mats: ResMut<Assets<DownsSkyMat>>,
    wind_field: Res<wind::WindField>,
    local_field: Res<field::LocalField>,
    launch: Res<quality::LaunchConfig>,
    assets: Res<AssetServer>,
    mut cursor: Single<&mut CursorOptions>,
) {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let sunset = std::env::args().any(|a| a == "--sunset");
    let clouds = make_cloud_map(&mut images);
    // Day and sunset share a single linearly filterable RGB9E5 texture.
    let sky_radiance = images.add(Image::new(
        Extent3d {
            width: 2048,
            height: 1024,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        include_bytes!("../../assets/downs_sky.bin").to_vec(),
        TextureFormat::Rgb9e5Ufloat,
        RenderAssetUsages::RENDER_WORLD,
    ));
    let pebbles = load_repeating(&assets, "river_pebbles.png");
    let turf = load_repeating(&assets, "grass_ground.png");
    let soil = load_repeating(&assets, "forest_ground_04.png");
    let litter = load_repeating(&assets, "forest_leaves_03.png");

    let mut grading = ColorGrading::default();
    grading.global.post_saturation = 0.92;
    grading.midtones.contrast = 1.07;
    grading.highlights.gain = 1.00;

    let initial_cam = if std::env::args().any(|a| a == "--floor") {
        woodland_floor()
    } else if std::env::args().any(|a| a == "--grove") {
        grove_view()
    } else if std::env::args().any(|a| a == "--river") {
        river_bank_view()
    } else if std::env::args().any(|a| a == "--wide") {
        wide_ridge_view()
    } else if std::env::args().any(|a| a == "--lookdown") {
        lookdown_view()
    } else {
        overlook_view()
    };

    commands.spawn((
        DownsCamera,
        Camera3d::default(),
        bevy::render::view::Hdr,
        bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
        grading,
        bevy::anti_alias::fxaa::Fxaa::default(),
        bevy::post_process::bloom::Bloom {
            intensity: 0.042,
            ..bevy::post_process::bloom::Bloom::NATURAL
        },
        bevy::render::view::NoIndirectDrawing,
        Msaa::Off,
        Projection::Perspective(PerspectiveProjection {
            fov: 62.0f32.to_radians(),
            near: 0.15,
            far: 9800.0,
            ..default()
        }),
        initial_cam,
    ));

    // Sky dome (1 draw call, large enough to enclose the 6.8 km mountain ring)
    commands.spawn((
        FollowSky,
        Name::new("Downs Sky"),
        Mesh3d(meshes.add(Sphere::new(8200.0).mesh().uv(40, 20))),
        MeshMaterial3d(sky_mats.add(DownsSkyMat {
            sky_radiance: sky_radiance.clone(),
            lighting: Vec4::new(0.68, 0.48, -0.55, 1.0),
            sky_state: Vec4::new(0.0, 0.0, 0.48, 1.0),
            clouds: clouds.clone(),
        })),
        NotShadowCaster,
    ));

    // Distant sweeping highland mountain ranges (0.52-6.8 km, 1 draw call!)
    commands.spawn((
        Name::new("Highland Mountains"),
        Mesh3d(meshes.add(build_mountain_ring(256, 56))),
        MeshMaterial3d(mountain_mats.add(DownsMountainsMat {
            lighting: Vec4::new(0.68, 0.48, -0.55, 1.0),
            sky_state: Vec4::new(0.0, 0.0, 0.48, 1.0),
            focus: Vec4::ZERO,
            clouds: clouds.clone(),
        })),
        bevy::camera::visibility::NoFrustumCulling,
        NotShadowCaster,
    ));

    // Mega-scale rolling terrain (1 draw call, radial 152x152 grid out to 780 m)
    commands.spawn((
        Name::new("Mega Terrain"),
        Mesh3d(meshes.add(build_unit_grid(152))),
        MeshMaterial3d(terrain_mats.add(DownsTerrainMat {
            sky_radiance: sky_radiance.clone(),
            lighting: Vec4::new(0.68, 0.48, -0.55, 1.0),
            sky_state: Vec4::new(0.0, 0.0, 0.48, 1.0),
            focus: Vec4::ZERO,
            clouds: clouds.clone(),
            pebbles: pebbles.clone(),
            turf,
            wind: wind_field.texture.clone(),
            soil,
            litter,
            clump: local_field.clump_tex.clone(),
            woods: default(),
        })),
        bevy::camera::visibility::NoFrustumCulling,
        NotShadowCaster,
    ));

    // Wide refracting pebble river (1 zero-copy premultiplied draw call so submerged boulders, weeds & fish shine through)
    commands.spawn((
        Name::new("Wide River"),
        Mesh3d(meshes.add(build_unit_grid(88))),
        MeshMaterial3d(water_mats.add(DownsWaterMat {
            sky_radiance: sky_radiance.clone(),
            lighting: Vec4::new(0.68, 0.48, -0.55, 1.0),
            sky_state: Vec4::new(0.0, 0.0, 0.48, 1.0),
            focus: Vec4::ZERO,
            clouds: clouds.clone(),
            pebbles,
            woods: default(),
            ripple_info: Vec4::ZERO,
            ripples: default(),
            boulders: [Vec4::ZERO; river_life::MAX_WATER_BOULDERS],
        })),
        bevy::camera::visibility::NoFrustumCulling,
        NotShadowCaster,
    ));

    // 6-species GPU-instanced opaque meadow flora (6 draw calls total!)
    grass::spawn_rings(
        &mut commands,
        &mut meshes,
        wind_field.texture.clone(),
        clouds.clone(),
        local_field.terrain_tex.clone(),
        local_field.clump_tex.clone(),
        launch.quality,
    );

    // Quiet top-right status pill (padded container + crisp text child, hidden on --clean)
    commands
        .spawn((
            if launch.clean {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            },
            Node {
                position_type: PositionType::Absolute,
                top: px(14),
                right: px(14),
                padding: UiRect::axes(px(12), px(6)),
                ..default()
            },
            BorderRadius::all(px(6)),
            BackgroundColor(Color::srgba(0.03, 0.04, 0.05, 0.60)),
        ))
        .with_children(|parent| {
            parent.spawn((
                HudText,
                Text::new(""),
                TextFont {
                    font_size: 13.5,
                    ..default()
                },
                TextColor(Color::srgba(0.94, 0.93, 0.90, 0.92)),
            ));
        });

    if !smoke {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }

    commands.insert_resource(SceneState {
        _clouds: clouds,
        drift: Vec2::ZERO,
        golden_hour: sunset,
        trail: [Vec4::ZERO; 4],
        trail_idx: 0,
        last_step: initial_cam.translation.xz(),
        smoke,
        traverse: smoke && std::env::args().any(|a| a == "--traverse"),
        frame_times: Vec::new(),
        fps_frames: 0,
        fps_last: 0.0,
        fps: 0.0,
        samples: 0,
        hud_expanded: false,
    });
}

#[allow(clippy::too_many_arguments)]
pub fn control(
    time: Res<Time>,
    real_time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<AccumulatedMouseMotion>,
    mut state: ResMut<SceneState>,
    woods: Res<woods::Woods>,
    mut wind_field: ResMut<wind::WindField>,
    weather: Res<weather::WeatherState>,
    quality: Res<quality::QualityState>,
    tour: Res<quality::ScenicTour>,
    mut cam: Single<&mut Transform, With<DownsCamera>>,
    mut sky_follow: Query<&mut Transform, (With<FollowSky>, Without<DownsCamera>)>,
    mut hud: Single<&mut Text, With<HudText>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut win: Single<&mut Window>,
) {
    let dt = time.delta_secs().min(0.05);

    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
        return;
    }
    if keys.just_pressed(KeyCode::KeyV) {
        win.present_mode = if win.present_mode == bevy::window::PresentMode::AutoNoVsync {
            bevy::window::PresentMode::AutoVsync
        } else {
            bevy::window::PresentMode::AutoNoVsync
        };
    }
    if keys.just_pressed(KeyCode::KeyG) {
        wind_field.preset = (wind_field.preset + 1) % 3;
    }
    if keys.just_pressed(KeyCode::KeyT) {
        state.golden_hour = !state.golden_hour;
    }
    if keys.just_pressed(KeyCode::F1) {
        state.hud_expanded = !state.hud_expanded;
    }
    if keys.just_pressed(KeyCode::Digit5) {
        **cam = woodland_floor();
    } else if keys.just_pressed(KeyCode::Digit4) {
        **cam = grove_view();
    } else if keys.just_pressed(KeyCode::Digit1) {
        **cam = overlook_view();
    } else if keys.just_pressed(KeyCode::Digit2) {
        **cam = river_bank_view();
    } else if keys.just_pressed(KeyCode::Digit3) {
        **cam = wide_ridge_view();
    }

    if !state.smoke && !tour.active && win.focused {
        let (yaw, pitch, _) = cam.rotation.to_euler(EulerRot::YXZ);
        let delta = mouse.delta * 0.0024;
        let yaw = yaw - delta.x;
        let pitch = (pitch - delta.y).clamp(-1.45, 1.45);
        cam.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);

        let down = |k| keys.pressed(k) as u8 as f32;
        let input = Vec3::new(
            down(KeyCode::KeyD) - down(KeyCode::KeyA),
            0.0,
            down(KeyCode::KeyS) - down(KeyCode::KeyW),
        )
        .normalize_or_zero();
        let speed = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
            16.0
        } else {
            5.8
        };
        let motion = Quat::from_rotation_y(yaw) * input * speed;
        let next = woods.walk(cam.translation.xz(), motion.xz() * dt);
        cam.translation.x = next.x;
        cam.translation.z = next.y;
        let ground = terrain_height(cam.translation.xz()).max(-0.55);
        cam.translation.y = ground + 1.75;
    }

    if state.traverse {
        // Cross the local terrain cache and the woodland streaming boundaries.
        let t = (real_time.elapsed_secs() - 2.).clamp(0., 10.);
        let p = Vec2::new(-58. + 2.7 * t, 42. - 11. * t);
        **cam = Transform::from_xyz(p.x, terrain_height(p).max(0.) + 1.75, p.y)
            .looking_to(Vec3::new(0.45, -0.11, -1.), Vec3::Y);
        if t > 0. {
            state.frame_times.push(real_time.delta_secs() * 1000.);
        }
        if t >= 10. {
            state.frame_times.sort_unstable_by(f32::total_cmp);
            let times = &state.frame_times;
            let n = times.len();
            println!(
                "traverse frames={n} median={:.2}ms p95={:.2}ms max={:.2}ms",
                times[n / 2],
                times[n * 95 / 100],
                times[n - 1]
            );
            exit.write(AppExit::Success);
        }
    }
    for slot in &mut state.trail {
        slot.z = (slot.z - dt * 0.55).max(0.0);
    }
    let pos_xz = cam.translation.xz();
    if pos_xz.distance_squared(state.last_step) > 0.65 * 0.65 {
        state.last_step = pos_xz;
        let idx = state.trail_idx;
        state.trail[idx] = Vec4::new(pos_xz.x, pos_xz.y, 1.0, 0.0);
        state.trail_idx = (idx + 1) % 4;
    }

    for mut t in &mut sky_follow {
        t.translation.x = cam.translation.x;
        t.translation.z = cam.translation.z;
    }

    state.drift = (state.drift + wind_field.main_dir * dt * 0.006).rem_euclid(Vec2::ONE);

    state.fps_frames += 1;
    let now = real_time.elapsed_secs_f64();
    let span = now - state.fps_last;
    if state.fps_frames >= 2 && span >= 1.0 {
        state.fps = state.fps_frames as f64 / span;
        state.fps_frames = 0;
        state.fps_last = now;
        state.samples += 1;

        hud.0 = quality::format_hud_pill(
            state.fps,
            state.hud_expanded,
            quality.preset,
            tour.active,
            &wind_field,
            &weather,
            &win,
            cam.translation,
        );

        if state.smoke {
            let (rw, rh, _) = quality::scaled_render_dims(
                quality.preset,
                win.physical_width(),
                win.physical_height(),
            );
            println!(
                "sample={} fps={:.1} ms={:.1} res={}x{} render={}x{} quality={} wind={} weather={}",
                state.samples,
                state.fps,
                1000.0 / state.fps.max(1.0),
                win.physical_width(),
                win.physical_height(),
                rw,
                rh,
                quality.preset.label(),
                wind_field.preset_name(),
                weather.label()
            );
            let out_name = std::env::args()
                .skip_while(|a| a != "--out")
                .nth(1)
                .unwrap_or_else(|| "downs-capture.png".to_string());
            if !state.traverse && state.samples == 5 {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(out_name));
            }
            if !state.traverse && state.samples >= 7 {
                exit.write(AppExit::Success);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn sync_materials(
    state: Res<SceneState>,
    wind_field: Res<wind::WindField>,
    local_field: Res<field::LocalField>,
    weather: Res<weather::WeatherState>,
    mut cam: Single<(&Transform, &mut ColorGrading), With<DownsCamera>>,
    mut terrain_mats: ResMut<Assets<DownsTerrainMat>>,
    mut mountain_mats: ResMut<Assets<DownsMountainsMat>>,
    mut water_mats: ResMut<Assets<DownsWaterMat>>,
    mut sky_mats: ResMut<Assets<DownsSkyMat>>,
    mut grass_rings: Query<&mut grass::GrassRing>,
    mut canopy: ResMut<Assets<woods::Canopy>>,
) {
    let day = weather.day_factor();
    let sun_dir = if state.golden_hour {
        Vec3::new(0.64, 0.165, -0.75).normalize()
    } else {
        Vec3::new(0.68, 0.57, -0.55).normalize()
    };
    let lighting = sun_dir.extend(day);

    let base_cover = 0.47 + 0.06 * (wind_field.time * 0.025).sin();
    let cover = weather.cloud_cover(base_cover);
    let wind_strength = wind_field.strength * weather.wind_boost();
    let sky_state = Vec4::new(state.drift.x, state.drift.y, cover, wind_strength);

    let (cam_tf, ref mut grading) = *cam;
    grading.global.exposure = weather.exposure_offset();
    grading.global.post_saturation = weather.post_saturation();
    grading.midtones.contrast = weather.midtones_contrast();

    let pos_xz = cam_tf.translation.xz();
    let snapped = (pos_xz / 2.0).floor() * 2.0;
    let focus_terrain = Vec4::new(snapped.x, wind_field.time, snapped.y, 0.0);
    let focus_wind = Vec4::new(
        wind_field.center.x,
        wind_field.time,
        wind_field.center.y,
        1.0,
    );
    let field_focus = Vec4::new(
        local_field.center.x,
        field::TERRAIN_SPAN,
        local_field.center.y,
        wind::WIND_SPAN,
    );

    for (_, m) in canopy.iter_mut() {
        m.sun = lighting;
        m.sky = sky_state;
    }
    for (_, m) in terrain_mats.iter_mut() {
        m.lighting = lighting;
        m.sky_state = sky_state;
        m.focus = focus_terrain;
    }
    for (_, m) in mountain_mats.iter_mut() {
        m.lighting = lighting;
        m.sky_state = sky_state;
        m.focus = focus_terrain;
    }
    for (_, m) in water_mats.iter_mut() {
        m.lighting = lighting;
        m.sky_state = sky_state;
        m.focus = focus_terrain;
    }
    for (_, m) in sky_mats.iter_mut() {
        m.lighting = lighting;
        m.sky_state = sky_state;
    }
    let contact = Vec4::new(pos_xz.x, pos_xz.y, 0.0, 0.0);
    for mut ring in &mut grass_rings {
        ring.uniforms.lighting = lighting;
        ring.uniforms.sky_state = sky_state;
        ring.uniforms.focus = focus_wind;
        ring.uniforms.field_focus = field_focus;
        ring.uniforms.contact = contact;
        ring.uniforms.trail = state.trail;
    }
}
