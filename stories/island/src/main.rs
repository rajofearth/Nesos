#![cfg_attr(feature = "portable", windows_subsystem = "windows")]
mod avatar;
mod cover;
mod forest;
mod horizon;
mod menu;
#[cfg(feature = "portable")]
mod portable;
mod stream;
use bevy::camera::visibility::RenderLayers;
#[derive(Component)]
struct Player;
#[derive(Component)]
struct Mirror;

mod meadow;
mod metrics;
mod rendering;
mod ripples;
mod weather;
mod wildlife;
mod world;
use bevy::{
    input::mouse::AccumulatedMouseMotion,
    light::{CascadeShadowConfigBuilder, NotShadowCaster},
    prelude::*,
    render::{
        render_resource::AsBindGroup,
        view::screenshot::{Screenshot, save_to_disk},
    },
    shader::ShaderRef,
    window::{CursorGrabMode, CursorOptions},
};
use std::io::Write;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct Water {
    #[texture(106)]
    #[sampler(107)]
    pub clouds: Handle<Image>,
    #[uniform(108)]
    pub sky_state: Vec4,
    #[uniform(0)]
    lighting: Vec4,
    #[uniform(3)]
    wake: [Vec4; 4],
    #[uniform(4)]
    beam: Vec4,
    #[uniform(5)]
    ray: Vec4,
    #[uniform(7)]
    ripples: [Vec4; 513],
    #[uniform(6)]
    bed: [Vec4; 257],
    #[texture(1)]
    #[sampler(2)]
    reflection: Handle<Image>,
}
impl Material for Water {
    fn fragment_shader() -> ShaderRef {
        "water.wgsl".into()
    }
    fn vertex_shader() -> ShaderRef {
        "water.wgsl".into()
    }
    fn reads_view_transmission_texture(&self) -> bool {
        true
    }
}
#[derive(Resource)]
struct Trunks(Vec<(f32, f32)>);
#[derive(Resource)]
struct Session {
    file: std::fs::File,
    seen: std::collections::HashSet<Entity>,
    dir: std::path::PathBuf,
    trees: usize,
    frames: u32,
    last: f64,
    samples: u32,
    smoke: bool,
}
fn main() {
    #[cfg(feature = "portable")]
    let folder = portable::install().expect("Cannot unpack Nēsos assets");
    #[cfg(not(feature = "portable"))]
    let folder = "assets".to_string();

    let smoke = std::env::args().any(|a| a == "--smoke");
    std::fs::create_dir_all("logs").unwrap();
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let dir = std::env::current_dir()
        .unwrap()
        .join(format!("logs/run-{id}"));
    std::fs::create_dir_all(&dir).unwrap();
    let run_dir = dir.clone();
    App::new()
        .init_resource::<avatar::Body>()
        .add_plugins(menu::plugin)
        .insert_resource(Session {
            seen: default(),
            file: std::fs::File::create(dir.join("session.log")).unwrap(),
            dir,
            trees: 0,
            frames: 0,
            last: 0.,
            samples: 0,
            smoke,
        })
        .insert_resource(bevy::light::DirectionalLightShadowMap { size: 1024 })
        .insert_resource(ClearColor(Color::srgb(0.74, 0.82, 0.86)))
        .insert_resource(AmbientLight {
            brightness: 610.,
            color: Color::srgb(0.82, 0.90, 1.),
            ..default()
        })
        .add_plugins((
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: folder,
                    ..default()
                })
                .set(bevy::render::RenderPlugin {
                    render_creation: bevy::render::settings::WgpuSettings {
                        backends: Some(
                            bevy::render::settings::Backends::from_env()
                                .unwrap_or(bevy::render::settings::Backends::VULKAN),
                        ),
                        ..default()
                    }
                    .into(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Nēsos  /  River meadow".into(),
                        resolution: if !std::env::args().any(|a| a == "--native") {
                            bevy::window::WindowResolution::new(1280, 800)
                        } else {
                            bevy::window::WindowResolution::new(1920, 1200)
                        }
                        .with_scale_factor_override(1.),
                        ..default()
                    }),
                    ..default()
                }),
            #[cfg(feature = "firstone")]
            firstone_assets,
            MaterialPlugin::<Water> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            },
            MaterialPlugin::<stream::Terrain>::default(),
            MaterialPlugin::<horizon::Sky> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            },
            MaterialPlugin::<horizon::Ridge> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            },
            MaterialPlugin::<meadow::Grass>::default(),
        ))
        .add_systems(
            Update,
            profile.run_if(|| std::env::args().any(|a| a == "--profile")),
        )
        .init_resource::<weather::Weather>()
        .init_resource::<rendering::Lighting>()
        .add_systems(
            Startup,
            (
                setup,
                avatar::spawn,
                avatar::equipment,
                meadow::plant,
                stream::init,
                horizon::spawn,
                wildlife::spawn,
            ),
        )
        .add_systems(
            Update,
            (
                forest::soften_boundary,
                forest::filter_landscape,
                diagnostics,
                walk,
                avatar::pose,
                avatar::flashlight,
                avatar::animate,
                stream::update,
                cover::update,
                sync_mirror,
                mix_surf,
                wildlife::update,
                report,
            )
                .chain(),
        )
        .add_systems(
            PostUpdate,
            avatar::grip
                .after(bevy::app::AnimationSystems)
                .before(TransformSystems::Propagate),
        )
        .run();
    archive_run(&run_dir);
}
fn setup(
    lighting: Res<rendering::Lighting>,
    weather: Res<crate::weather::Weather>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    win: Single<&Window>,
    mut images: ResMut<Assets<Image>>,
    mut wind: ResMut<Assets<meadow::Grass>>,
    mut water: ResMut<Assets<Water>>,
    assets: Res<AssetServer>,
    mut session: ResMut<Session>,
    mut cursor: Single<&mut CursorOptions>,
) {
    world::spawn(&mut commands, &mut meshes, &mut mats, &assets, &lighting);
    session.trees = forest::spawn(
        &mut commands,
        &mut meshes,
        &mut mats,
        &assets,
        &mut wind,
        &weather,
        &lighting,
    );
    let reflection = images.add(Image::new_target_texture(
        (win.physical_width() / 4).max(1),
        (win.physical_height() / 4).max(1),
        bevy::render::render_resource::TextureFormat::bevy_default(),
    ));
    commands.spawn((
        stream::Follow,
        bevy::light::FogVolume {
            density_factor: 0.008,
            scattering: 0.22,
            absorption: 0.12,
            light_intensity: 0.16,
            ..default()
        },
        Transform::from_xyz(0., 2., 0.).with_scale(Vec3::new(125., 7., 125.)),
    ));
    commands.spawn((
        Mirror,
        Camera3d::default(),
        Camera {
            order: -1,
            target: reflection.clone().into(),
            ..default()
        },
        Msaa::Off,
        bevy::render::view::NoIndirectDrawing,
        DistanceFog {
            color: Color::srgb(0.68, 0.76, 0.8),
            falloff: FogFalloff::Exponential { density: 0.015 },
            ..default()
        },
    ));
    commands.spawn((
        stream::Follow,
        Name::new("River"),
        RenderLayers::layer(1),
        Mesh3d(meshes.add(Plane3d::default().mesh().size(260., 260.).subdivisions(156))),
        MeshMaterial3d(water.add(Water {
            clouds: weather.map.clone(),
            sky_state: Vec4::ZERO,
            wake: [Vec4::ZERO; 4],
            beam: Vec4::ZERO,
            ray: Vec4::ZERO,
            ripples: [Vec4::ZERO; 513],
            bed: [Vec4::ZERO; 257],
            lighting: Vec4::Y,
            reflection,
        })),
        NotShadowCaster,
    ));
    commands.spawn((
        RenderLayers::layer(0).with(1).with(2),
        bevy::light::VolumetricLight,
        DirectionalLight {
            illuminance: 9200.,
            shadows_enabled: true,
            color: Color::srgb(1., 0.94, 0.84),
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            first_cascade_far_bound: 17.,
            overlap_proportion: 0.22,
            maximum_distance: 54.,
            ..default()
        }
        .build(),
        Transform::from_xyz(18., 21., -75.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Player,
        stream::grade(),
        bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
        SpatialListener::new(0.7),
        IsDefaultUiCamera,
        RenderLayers::layer(0).with(1),
        Camera3d::default(),
        bevy::render::view::Hdr,
        bevy::anti_alias::fxaa::Fxaa::default(),
        bevy::post_process::bloom::Bloom {
            intensity: 0.065,
            ..bevy::post_process::bloom::Bloom::NATURAL
        },
        bevy::render::view::NoIndirectDrawing,
        Projection::Perspective(PerspectiveProjection {
            far: 2600.,
            ..default()
        }),
        Msaa::Off,
        river_view(),
        DistanceFog {
            color: Color::linear_rgb(0.61, 0.72, 0.8),
            directional_light_color: Color::srgba(1., 0.86, 0.64, 0.08),
            directional_light_exponent: 12.,
            falloff: FogFalloff::Exponential { density: 0.015 },
        },
    ));
    commands.spawn((
        avatar::Hint,
        Visibility::Hidden,
        Text::new("F   Toggle flashlight"),
        TextFont {
            font_size: 17.,
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            bottom: px(30),
            left: px(28),
            padding: UiRect::axes(px(14), px(8)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.01, 0.02, 0.03, 0.72)),
    ));
    commands.spawn((
        avatar::Lamp,
        RenderLayers::layer(0).with(1).with(2),
        SpotLight {
            color: Color::srgb(0.78, 0.89, 1.),
            intensity: 0.,
            range: 36.,
            inner_angle: 0.17,
            outer_angle: 0.56,
            shadows_enabled: true,
            shadow_map_near_z: 0.05,
            shadow_depth_bias: 0.012,
            shadow_normal_bias: 0.18,
            ..default()
        },
        Transform::default(),
    ));
    commands.spawn((
        menu::Hud(false),
        Visibility::Visible,
        Text::new(""),
        TextFont {
            font_size: 15.,
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            top: px(14),
            right: px(14),
            padding: UiRect::all(px(10)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.01, 0.03, 0.04, 0.78)),
    ));
    if !session.smoke {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
    for (id, file) in ["brook.ogg", "canopy.ogg", "breeze.ogg"]
        .into_iter()
        .enumerate()
    {
        commands.spawn((
            Sound(id),
            AudioPlayer::new(assets.load(file)),
            PlaybackSettings::LOOP
                .with_spatial(true)
                .with_volume(bevy::audio::Volume::Linear(0.)),
            Transform::default(),
        ));
    }
    let _ = writeln!(
        session.file,
        "start water.wgsl brook canopy breeze spatial loops | MSAA off | shadows 2 cascades 54m | fog exp 0.015"
    );
}
// Export only the current session. No uploaded data or desktop captures.
fn archive_run(dir: &std::path::Path) {
    let Some(root) = std::env::var_os("SystemRoot").map(std::path::PathBuf::from) else {
        return;
    };
    let mut tar = std::process::Command::new(root.join("System32/tar.exe"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        tar.creation_flags(0x08000000);
    }
    let archive = dir.with_extension("zip");
    if !tar
        .args(["-a", "-cf"])
        .arg(archive)
        .arg("-C")
        .arg(dir)
        .arg(".")
        .status()
        .is_ok_and(|s| s.success())
    {
        warn!("Archive failed. Raw session folder retained.");
    }
}
fn diagnostics(
    mut s: ResMut<Session>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    mut c: Commands,
    mut once: Local<bool>,
    mut shot: Local<u32>,
) {
    if !*once {
        *once = true;
        let modes = std::env::args()
            .filter(|a| {
                matches!(
                    a.as_str(),
                    "--profile"
                        | "--slope"
                        | "--roam"
                        | "--smoke"
                        | "--reach"
                        | "--menu"
                        | "--grove"
                        | "--wild"
                        | "--bark"
                )
            })
            .collect::<Vec<_>>();
        let _ = writeln!(
            s.file,
            "Nesos {} {} seed=710239 tests={modes:?}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::ARCH
        );
        if let Some(a) = adapter {
            let _ = writeln!(
                s.file,
                "gpu={} backend={:?} driver={} info={}",
                a.name, a.backend, a.driver, a.driver_info
            );
        }
    }
    let due = match *shot {
        0 => 2,
        1 => 12,
        n => 12 + (n - 1) * 45,
    };
    if s.samples >= due && *shot < 40 {
        *shot += 1;
        let name = format!("view-{}-{}.png", s.samples, *shot);
        let _ = writeln!(s.file, "screenshot={name}");
        c.spawn(Screenshot::primary_window())
            .observe(save_to_disk(s.dir.join(name)));
    }
}
fn walk(
    mut body: ResMut<avatar::Body>,
    obstacles: Query<(&Transform, &avatar::Prop), Without<Player>>,
    trunks: Res<Trunks>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
    mut cam: Single<&mut Transform, With<Player>>,
    win: Single<&Window>,
    session: Res<Session>,
    menu: Res<menu::Menu>,
) {
    if menu.stopped() || keys.pressed(KeyCode::AltLeft) {
        return;
    }
    if keys.just_pressed(KeyCode::F2)
        || (session.smoke && session.samples == 17 && std::env::args().any(|a| a == "--grove"))
    {
        body.pos = None;
        **cam = grove_view(&trunks);
        return;
    }
    if keys.just_pressed(KeyCode::F5) || (session.smoke && std::env::args().any(|a| a == "--reach"))
    {
        body.pos = None;
        **cam = reach_view();
        return;
    }
    if keys.just_pressed(KeyCode::F3) {
        body.pos = None;
        **cam = river_view();
        return;
    }
    if session.smoke && std::env::args().any(|a| a == "--lake") {
        **cam = Transform::from_xyz(-147., world::height(-147., 14.) + 1.7, 14.)
            .looking_at(Vec3::new(-105., 1., 9.), Vec3::Y);
        return;
    }
    if session.smoke && std::env::args().any(|a| a == "--wild") {
        **cam = Transform::from_xyz(-132., world::height(-132., 47.).max(0.) + 1.56, 47.)
            .looking_to(Vec3::new(0.5, -0.14, -0.85), Vec3::Y);
        return;
    }
    if session.smoke && std::env::args().any(|a| a == "--slope") {
        **cam = Transform::from_xyz(-26.2, world::height(-26.2, 39.5).max(0.) + 1.62, 39.5)
            .looking_to(Vec3::new(0.55, -0.12, -0.83), Vec3::Y);
        return;
    }
    if session.smoke && std::env::args().any(|a| a == "--bark") {
        **cam = bark_view(&trunks);
        return;
    }
    if session.smoke && std::env::args().any(|a| a == "--roam") {
        let t = time.elapsed_secs();
        let x = -7.
            - ((t - 3.).max(0.) * 15.)
                .min(145.)
                .min(((21. - t) * 19.).max(0.));
        cam.translation = Vec3::new(x, world::height(x, 17.) + 1.56, 17.);
        return;
    }
    if session.smoke && std::env::args().any(|a| a == "--cross") {
        let z = 0.;
        let x = world::river(z) + (time.elapsed_secs() - 16.) * 0.48;
        body.pos = Some(Vec3::new(x, world::height(x, z).max(-1.24), z));

        body.speed = 1.5;
        **cam = Transform::from_xyz(
            x - 2.7,
            world::height(x - 2.7, z + 2.).max(0.) + 1.95,
            z + 2.,
        )
        .looking_at(
            Vec3::new(x, world::height(x, z).max(-0.75) + 0.92, z),
            Vec3::Y,
        );
        return;
    }
    if (!win.focused || session.smoke)
        && !(session.smoke && std::env::args().any(|a| a == "--hiker"))
    {
        return;
    }
    let (yaw, pitch, _) = cam.rotation.to_euler(EulerRot::YXZ);
    let delta = if session.smoke {
        Vec2::ZERO
    } else {
        mouse.delta * menu.sensitivity()
    };
    let yaw = yaw - delta.x;
    cam.rotation = Quat::from_euler(EulerRot::YXZ, yaw, (pitch - delta.y).clamp(-1.5, 1.5), 0.);
    if keys.just_pressed(KeyCode::KeyV) {
        body.third = !body.third;
        body.facing = yaw + std::f32::consts::PI;
    }
    if keys.just_pressed(KeyCode::KeyC) {
        body.choice = (body.choice + 1) % 3;
    }
    let down = |k| (!session.smoke && keys.pressed(k)) as u8 as f32;
    let dir = Vec3::new(
        down(KeyCode::KeyD) - down(KeyCode::KeyA),
        0.,
        down(KeyCode::KeyS) - down(KeyCode::KeyW),
    )
    .normalize_or_zero();
    let speed = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
        if body.third { 4.35 } else { 7.5 }
    } else {
        if body.third { 1.72 } else { 3.4 }
    };
    let start = body.pos.unwrap_or(cam.translation);
    let motion = Quat::from_rotation_y(yaw) * dir;
    let mut p = start
        + motion
            * speed
            * time.delta_secs()
            * if world::height(start.x, start.z) < -0.5 {
                0.46
            } else {
                1.
            };
    for (tr, prop) in &obstacles {
        if !prop.fern && tr.scale.x > 0.48 {
            let d = p.xz() - tr.translation.xz();
            let r = 0.22 + tr.scale.x * 0.38;
            if d.length() < r {
                let v = tr.translation.xz() + d.normalize_or(Vec2::X) * r;
                p.x = v.x;
                p.z = v.y;
            }
        }
    }

    for &(x, z) in &trunks.0 {
        let delta = Vec2::new(p.x - x, p.z - z);
        if delta.length_squared() < 0.55 * 0.55 {
            let push = delta.normalize_or_zero() * 0.55;
            p.x = x + push.x;
            p.z = z + push.y;
        }
    }
    let h = world::height(p.x, p.z);
    {
        p.y = h.max(-1.55);
        body.pos = Some(p);
        body.speed = p.xz().distance(start.xz()) / time.delta_secs().max(0.001);
        p.y = (p.y + 1.62).max(0.32);
        let goal = if body.third {
            Some(yaw + std::f32::consts::PI)
        } else if motion.length_squared() > 0.01 {
            Some(motion.x.atan2(motion.z))
        } else {
            None
        };
        if let Some(goal) = goal {
            let diff = goal - body.facing;
            body.facing += diff.sin().atan2(diff.cos()) * (1. - (-18. * time.delta_secs()).exp());
        }
        if body.third {
            let root = p - Vec3::Y * 0.46;
            let mut arm = 4.1f32;
            for i in 1..=41 {
                let q = root + *cam.back() * i as f32 * 0.1;
                if q.y < world::height(q.x, q.z).max(0.) + 0.25
                    || trunks
                        .0
                        .iter()
                        .any(|&(x, z)| q.xz().distance_squared(Vec2::new(x, z)) < 0.32)
                {
                    arm = (i - 1) as f32 * 0.1;
                    break;
                }
            }
            body.arm = arm.min(body.arm + time.delta_secs() * 5.);
            if body.arm > 1.45 {
                p = root + *cam.back() * body.arm;
            }
        }
        cam.translation = p;
    }
}
#[derive(Component)]
struct Sound(usize);
fn mix_surf(
    menu: Res<menu::Menu>,
    cam: Single<&Transform, With<Player>>,
    trunks: Res<Trunks>,
    time: Res<Time>,
    mut sources: Query<(&Sound, &mut Transform, &mut SpatialAudioSink), Without<Player>>,
) {
    let p = cam.translation;
    // Integrate equal-length pieces of channel, avoiding abrupt flips at bends.
    let mut closest = Vec2::ZERO;
    let mut power = 0.;
    let mut last = Vec2::new(world::river(p.z - 26.), p.z - 26.);
    for i in -25..=26 {
        let z = p.z + i as f32;
        let point = Vec2::new(world::river(z), z);
        let delta = (point + last) * 0.5 - p.xz();
        let distance = delta.length();
        let weight = (1. - distance / 25.).max(0.).powi(2) * point.distance(last)
            / (distance * distance + 12.);
        power += weight;
        closest += delta.normalize_or_zero() * weight;
        last = point;
    }
    let river = (power * 2.8).min(1.).sqrt();
    let mut cover = 0.;
    let mut tree = Vec2::splat(1000.);
    for &(x, z) in &trunks.0 {
        let d = Vec2::new(x, z) - p.xz();
        cover += (1. - d.length() / 12.).max(0.);
        if d.length_squared() < tree.length_squared() {
            tree = d;
        }
    }
    let canopy = (cover / 5.).min(1.);
    let t = time.elapsed_secs();
    for (sound, mut tr, mut sink) in &mut sources {
        let (d, y, g) = match sound.0 {
            0 => (closest.normalize_or_zero(), -0.32, river * river * 0.66),
            1 => (tree.normalize_or_zero() * 0.52, 0.74, canopy * 0.29),
            _ => (
                Vec2::from_angle(t * 0.13) * 0.45,
                0.53,
                (1. - canopy * 0.85) * 0.19,
            ),
        };
        let goal = p + Vec3::new(d.x, y, d.y);
        tr.translation = if tr.translation.distance_squared(goal) > 5. {
            goal
        } else {
            tr.translation.lerp(goal, (time.delta_secs() * 15.).min(1.))
        };
        let old = sink.volume().to_linear();
        let gain = if menu.stopped() {
            0.
        } else {
            old + (g * menu.volume() - old) * (time.delta_secs() * 5.).min(1.)
        };
        sink.set_volume(bevy::audio::Volume::Linear(gain));
    }
}
fn sync_mirror(
    player: Single<&Transform, With<Player>>,
    mut mirror: Single<&mut Transform, (With<Mirror>, Without<Player>)>,
    mut camera: Single<&mut Camera, With<Mirror>>,
    time: Res<Time<Real>>,
    mut last: Local<f64>,
    sun: Single<&DirectionalLight>,
) {
    let mut eye = player.translation;
    eye.y = -eye.y;
    let mut dir = *player.forward();
    dir.y = -dir.y;
    let next = Transform::from_translation(eye).looking_to(dir, Vec3::Y);
    let now = time.elapsed_secs_f64();
    if sun.illuminance < 440. {
        camera.is_active = false;
        return;
    }
    camera.is_active = next.translation.distance_squared(mirror.translation) > 0.00001
        || next.rotation.dot(mirror.rotation).abs() < 0.9999999
        || now - *last > 0.12;
    if camera.is_active {
        *last = now;
        **mirror = next;
    }
}
fn report(
    stream: Res<stream::Map>,
    trunks: Res<Trunks>,
    camera: Single<(&Camera, &GlobalTransform), With<Player>>,
    mut s: ResMut<Session>,
    time: Res<Time<Real>>,
    cam: Single<&Transform, With<Player>>,
    win: Single<&Window>,
    view: Single<&bevy::camera::visibility::VisibleEntities, With<Player>>,
    mut text: Single<(&mut Text, &menu::Hud)>,
    objects: Query<(
        Entity,
        &Mesh3d,
        &ViewVisibility,
        Option<&Name>,
        &GlobalTransform,
    )>,
    meshes: Res<Assets<Mesh>>,
    mats: Res<Assets<StandardMaterial>>,
    audio: Query<(&Sound, &SpatialAudioSink, &Transform)>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    s.frames += 1;
    let now = time.elapsed_secs_f64();
    let dt = now - s.last;
    if s.frames < 2 || dt < 1.0 {
        return;
    }
    let fps = s.frames as f64 / dt;
    s.frames = 0;
    s.last = now;
    s.samples += 1;
    let in_view: std::collections::HashSet<Entity> =
        view.entities.values().flatten().copied().collect();
    s.seen.retain(|e| objects.contains(*e));
    let mut visible = 0;
    let mut indices = 0;
    let mut ids = String::new();
    for (e, m, v, name, transform) in &objects {
        let Some(mesh) = meshes.get(&m.0) else {
            continue;
        };
        if s.seen.insert(e) {
            let _ = writeln!(
                s.file,
                "entity={e} name={name:?} xyz={:?} mesh={:?} vertices={} indices={}",
                transform.translation(),
                m.id(),
                mesh.count_vertices(),
                mesh.indices().map_or(0, |i| i.len())
            );
        }
        if v.get() && in_view.contains(&e) {
            visible += 1;
            indices += mesh.indices().map_or(mesh.count_vertices(), |i| i.len());
            ids.push_str(&format!("{e} "));
        }
    }
    let p = cam.translation;
    let (lens, pose) = *camera;
    let size = lens.logical_viewport_size().unwrap_or_default();
    let framed = trunks
        .0
        .iter()
        .filter(|&&(x, z)| {
            let point = Vec3::new(x, world::height(x, z) + 2., z);
            lens.world_to_viewport(pose, point)
                .is_ok_and(|p| p.cmpge(Vec2::ZERO).all() && p.cmple(size).all())
        })
        .count();
    let label = format!(
        "NESOS    {:.0} FPS   {:.1} ms    {} x {}\n{}\nXYZ  {:.1}  {:.1}  {:.1}\nTrunks in view cone {framed} / {}    meshes {}    materials {}\nvisible {} / {}    {:.2} M triangles    audio sinks {}",
        fps,
        1000. / fps,
        win.physical_width(),
        win.physical_height(),
        metrics::read(),
        p.x,
        p.y,
        p.z,
        trunks.0.len(),
        meshes.len(),
        mats.len(),
        visible,
        objects.iter().count(),
        indices as f32 / 3e6,
        audio.iter().count()
    );
    let label = format!("{label}\n{}", stream.status());
    text.0.0 = if text.1.0 {
        label.clone()
    } else {
        format!("{fps:.0} FPS")
    };
    let _ = writeln!(
        s.file,
        "t={now:.2} {} forward={:?} sources={:?} visible=[{ids}]",
        label.replace('\n', " | "),
        cam.forward(),
        audio
            .iter()
            .map(|(sound, sink, tr)| (sound.0, sink.volume(), tr.translation))
            .collect::<Vec<_>>()
    );
    if s.smoke && s.samples == 6 && std::env::args().any(|a| a == "--menu") {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("pause.png"));
    }
    if s.smoke && s.samples == 16 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("capture.png"));
    }
    if s.smoke && s.samples == 23 && std::env::args().any(|a| a == "--grove") {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("grove.png"));
    }
    if s.smoke
        && s.samples
            >= if std::env::args().any(|a| a == "--profile") {
                53
            } else if std::env::args().any(|a| a == "--grove") {
                27
            } else {
                21
            }
    {
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn meadow_bounds() {
        assert!(world::height(-7., 17.) > 0.);
        for z in -25..=25 {
            for x in -25..=25 {
                assert!(world::height(x as f32, z as f32).is_finite());
            }
        }
    }
    #[test]
    fn river_channel() {
        for i in -12..=20 {
            let z = i as f32;
            assert!(world::height(world::river(z), z) < 0.);
        }
    }
}

fn reach_view() -> Transform {
    let z = 74.;
    let x = world::river(z) - 8.;
    Transform::from_xyz(x, world::height(x, z) + 1.56, z)
        .looking_at(Vec3::new(world::river(z - 4.), 0.25, z - 4.), Vec3::Y)
}
fn river_view() -> Transform {
    Transform::from_xyz(-7., world::height(-7., 17.) + 1.18, 17.).with_rotation(Quat::from_euler(
        EulerRot::YXZ,
        -0.66,
        -0.114,
        0.,
    ))
}
fn bark_view(trunks: &Trunks) -> Transform {
    let mut spots = trunks.0.clone();
    spots.sort_by(|a, b| {
        let da = (a.0 + 7.).powi(2) + (a.1 - 17.).powi(2);
        let db = (b.0 + 7.).powi(2) + (b.1 - 17.).powi(2);
        da.total_cmp(&db)
    });
    for (x, z) in spots {
        let ground = world::height(x, z);
        if ground < 0.38 {
            continue;
        }
        for i in 0..12 {
            let angle = 0.7 + i as f32 * std::f32::consts::TAU / 12.;
            let (dx, dz) = (angle.cos(), angle.sin());
            let (cx, cz) = (x + dx * 2.35, z + dz * 2.35);
            let eye_ground = world::height(cx, cz);
            if eye_ground < 0.34 {
                continue;
            }
            if trunks
                .0
                .iter()
                .any(|&(tx, tz)| (tx - cx).hypot(tz - cz) < 1.15)
            {
                continue;
            }
            return Transform::from_xyz(cx, eye_ground + 1.55, cz)
                .looking_at(Vec3::new(x, ground + 1.35, z), Vec3::Y);
        }
    }
    river_view()
}
fn grove_view(trunks: &Trunks) -> Transform {
    let x = (-20..=-14)
        .map(|i| i as f32)
        .max_by_key(|x| {
            trunks
                .0
                .iter()
                .map(|(a, b)| ((a - x).hypot(b - 18.) * 100.) as i32)
                .min()
        })
        .unwrap();
    Transform::from_xyz(x, world::height(x, 18.) + 1.56, 18.).with_rotation(Quat::from_euler(
        EulerRot::YXZ,
        -0.24,
        -0.015,
        0.,
    ))
}
fn profile(
    s: Res<Session>,
    mut last: Local<u32>,

    mut sun: Single<&mut DirectionalLight>,
    mut objects: Query<(&Name, &mut Visibility)>,
) {
    if s.samples == *last {
        return;
    }
    *last = s.samples;
    match s.samples {
        24 => sun.shadows_enabled = false,
        30 => sun.shadows_enabled = true,
        31 | 37 | 38 | 44 | 45 | 51 => {
            let (prefix, hide) = match s.samples {
                31 | 37 => ("Meadow ", s.samples == 31),
                38 | 44 => ("Forest needles", s.samples == 38),
                _ => ("River", s.samples == 45),
            };
            for (name, mut v) in &mut objects {
                if name.as_str().starts_with(prefix) {
                    *v = if hide {
                        Visibility::Hidden
                    } else {
                        Visibility::Inherited
                    };
                }
            }
        }
        _ => {}
    }
}

#[cfg(feature = "firstone")]
fn firstone_assets(app: &mut App) {
    bevy::asset::embedded_asset!(app, "firstone/fernA.glb");
    bevy::asset::embedded_asset!(app, "firstone/fernB.glb");
    bevy::asset::embedded_asset!(app, "firstone/fernC.glb");

    bevy::asset::embedded_asset!(app, "firstone/rockA.glb");
    bevy::asset::embedded_asset!(app, "firstone/rockB.glb");
    bevy::asset::embedded_asset!(app, "firstone/rockC.glb");

    bevy::asset::embedded_asset!(app, "firstone/distant.png");
    bevy::asset::embedded_asset!(app, "firstone/A.png");
    bevy::asset::embedded_asset!(app, "firstone/B.png");
    bevy::asset::embedded_asset!(app, "firstone/bark.png");
    bevy::asset::embedded_asset!(app, "firstone/D.png");
    bevy::asset::embedded_asset!(app, "firstone/gravel.png");
    bevy::asset::embedded_asset!(app, "firstone/heather.png");
    bevy::asset::embedded_asset!(app, "firstone/moss.png");
    bevy::asset::embedded_asset!(app, "firstone/rock.png");
    bevy::asset::embedded_asset!(app, "firstone/soil.png");
    bevy::asset::embedded_asset!(app, "firstone/turf.png");
}
