#![cfg_attr(feature = "portable", windows_subsystem = "windows")]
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
    #[uniform(0)]
    _scale: f32,
    #[texture(1)]
    #[sampler(2)]
    reflection: Handle<Image>,
}
impl Material for Water {
    fn fragment_shader() -> ShaderRef {
        "water.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}
#[derive(Resource)]
struct Trunks(Vec<(f32, f32)>);
#[derive(Resource)]
struct Session {
    file: std::fs::File,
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
    App::new()
        .add_plugins(menu::plugin)
        .insert_resource(Session {
            file: std::fs::File::create(format!("logs/{id}.log")).unwrap(),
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
            MaterialPlugin::<Water>::default(),
            MaterialPlugin::<horizon::Sky>::default(),
            MaterialPlugin::<meadow::Grass>::default(),
        ))
        .add_systems(
            Update,
            profile.run_if(|| std::env::args().any(|a| a == "--profile")),
        )
        .add_systems(
            Startup,
            (setup, meadow::plant, stream::init, horizon::spawn),
        )
        .add_systems(
            Update,
            (
                walk,
                stream::update,
                cover::update,
                sync_mirror,
                mix_surf,
                report,
            )
                .chain(),
        )
        .run();
}
fn setup(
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
    commands.spawn((
        stream::Follow,
        bevy::light::FogVolume {
            density_factor: 0.019,
            scattering: 0.32,
            absorption: 0.14,
            ..default()
        },
        Transform::from_xyz(0., 5., 0.).with_scale(Vec3::new(58., 15., 58.)),
    ));
    world::spawn(&mut commands, &mut meshes, &mut mats, &assets);
    session.trees = forest::spawn(&mut commands, &mut meshes, &mut mats, &assets, &mut wind);
    let reflection = images.add(Image::new_target_texture(
        win.physical_width() / 4,
        win.physical_height() / 4,
        bevy::render::render_resource::TextureFormat::bevy_default(),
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
            falloff: FogFalloff::Exponential { density: 0.024 },
            ..default()
        },
    ));
    commands.spawn((
        stream::Follow,
        Name::new("River"),
        RenderLayers::layer(1),
        Mesh3d(meshes.add(Plane3d::default().mesh().size(260., 260.))),
        MeshMaterial3d(water.add(Water {
            _scale: 1.,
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
            first_cascade_far_bound: 10.,
            maximum_distance: 36.,
            ..default()
        }
        .build(),
        Transform::from_xyz(18., 21., -75.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Player,
        stream::grade(),
        bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
        IsDefaultUiCamera,
        RenderLayers::layer(0).with(1),
        Camera3d::default(),
        bevy::render::view::Hdr,
        bevy::light::VolumetricFog {
            step_count: 9,
            ambient_intensity: 0.16,
            ..default()
        },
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
            directional_light_color: Color::srgba(1., 0.86, 0.64, 0.55),
            directional_light_exponent: 12.,
            falloff: FogFalloff::Exponential { density: 0.024 },
        },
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
    commands.spawn((
        AudioPlayer::new(assets.load("surf.ogg")),
        PlaybackSettings::LOOP,
    ));
    let _ = writeln!(
        session.file,
        "start water.wgsl surf.ogg loop requested | MSAA off | shadows 2 cascades 36m | fog exp 0.024"
    );
}
fn walk(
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
        **cam = grove_view(&trunks);
        return;
    }
    if keys.just_pressed(KeyCode::F5) || (session.smoke && std::env::args().any(|a| a == "--reach"))
    {
        **cam = reach_view();
        return;
    }
    if keys.just_pressed(KeyCode::F3) {
        **cam = river_view();
        return;
    }
    if session.smoke && std::env::args().any(|a| a == "--slope") {
        **cam = Transform::from_xyz(-26.2, 6.1, 39.5)
            .looking_to(Vec3::new(0.55, -0.12, -0.83), Vec3::Y);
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
    if !win.focused || session.smoke {
        return;
    }
    let (yaw, pitch, _) = cam.rotation.to_euler(EulerRot::YXZ);
    let yaw = yaw - mouse.delta.x * menu.sensitivity();
    cam.rotation = Quat::from_euler(
        EulerRot::YXZ,
        yaw,
        (pitch - mouse.delta.y * menu.sensitivity()).clamp(-1.52, 1.52),
        0.,
    );
    let down = |k| keys.pressed(k) as u8 as f32;
    let dir = Vec3::new(
        down(KeyCode::KeyD) - down(KeyCode::KeyA),
        0.,
        down(KeyCode::KeyS) - down(KeyCode::KeyW),
    )
    .normalize_or_zero();
    let speed = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
        7.5
    } else {
        3.4
    };
    let mut p = cam.translation + Quat::from_rotation_y(yaw) * dir * speed * time.delta_secs();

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
        p.y = h.max(-0.75) + 1.18 + 0.38 * ((-p.x - 10.) / 4.).clamp(0., 1.);
        cam.translation = p;
    }
}
fn mix_surf(
    menu: Res<menu::Menu>,
    cam: Single<&Transform, With<Player>>,
    mut sinks: Query<&mut AudioSink>,
) {
    let p = cam.translation;
    let shore = (1. - (p.x - world::river(p.z)).abs() / 22.).clamp(0., 1.);
    let gain = shore * shore * (3. - 2. * shore);
    for mut sink in &mut sinks {
        sink.set_volume(bevy::audio::Volume::Linear(gain * menu.volume()));
    }
}
fn sync_mirror(
    player: Single<&Transform, With<Player>>,
    mut mirror: Single<&mut Transform, (With<Mirror>, Without<Player>)>,
    mut camera: Single<&mut Camera, With<Mirror>>,
    time: Res<Time<Real>>,
    mut last: Local<f64>,
) {
    let mut eye = player.translation;
    eye.y = -eye.y;
    let mut dir = *player.forward();
    dir.y = -dir.y;
    let next = Transform::from_translation(eye).looking_to(dir, Vec3::Y);
    let now = time.elapsed_secs_f64();
    camera.is_active = next.translation.distance_squared(mirror.translation) > 0.00001
        || next.rotation.dot(mirror.rotation).abs() < 0.9999999
        || now - *last > 0.22;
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
    objects: Query<(Entity, &Mesh3d, &ViewVisibility, Option<&Name>)>,
    meshes: Res<Assets<Mesh>>,
    mats: Res<Assets<StandardMaterial>>,
    audio: Query<&AudioSink>,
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
    let mut visible = 0;
    let mut indices = 0;
    let mut ids = String::new();
    for (e, m, v, name) in &objects {
        let Some(mesh) = meshes.get(&m.0) else {
            continue;
        };
        if s.samples == 1 {
            let _ = writeln!(
                s.file,
                "entity={e} name={name:?} mesh={:?} vertices={} indices={}",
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
        "NESOS    {:.0} FPS   {:.1} ms    {} x {}\n{}\nXYZ  {:.1}  {:.1}  {:.1}\nTrunks in view cone {framed} / {}    meshes {}    materials {}\nvisible {} / {}    {:.2} M triangles    surf sinks {}",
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
        "t={now:.2} {} forward={:?} surf_gain={:?} visible=[{ids}]",
        label.replace('\n', " | "),
        cam.forward(),
        audio.iter().next().map(|sink| sink.volume())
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
    mut fog: Single<&mut bevy::light::VolumetricFog>,
    mut sun: Single<&mut DirectionalLight>,
    mut objects: Query<(&Name, &mut Visibility)>,
) {
    if s.samples == *last {
        return;
    }
    *last = s.samples;
    match s.samples {
        17 => fog.step_count = 1,
        23 => fog.step_count = 9,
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
