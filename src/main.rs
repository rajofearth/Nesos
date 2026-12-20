mod forest;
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
    panorama: Handle<Image>,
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
    let smoke = std::env::args().any(|a| a == "--smoke");
    std::fs::create_dir_all("logs").unwrap();
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    App::new()
        .insert_resource(Session {
            file: std::fs::File::create(format!("logs/{id}.log")).unwrap(),
            trees: 0,
            frames: 0,
            last: 0.,
            samples: 0,
            smoke,
        })
        .insert_resource(ClearColor(Color::srgb(0.74, 0.82, 0.86)))
        .insert_resource(AmbientLight {
            brightness: 610.,
            color: Color::srgb(0.82, 0.90, 1.),
            ..default()
        })
        .add_plugins((
            DefaultPlugins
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
                        resolution: bevy::window::WindowResolution::new(1920, 1200)
                            .with_scale_factor_override(1.),
                        ..default()
                    }),
                    ..default()
                }),
            MaterialPlugin::<Water>::default(),
            MaterialPlugin::<meadow::Grass>::default(),
        ))
        .add_systems(Startup, (setup, meadow::plant))
        .add_systems(Update, (walk, mix_surf, report, toggle_hud).chain())
        .run();
}
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut water: ResMut<Assets<Water>>,
    assets: Res<AssetServer>,
    mut session: ResMut<Session>,
    mut cursor: Single<&mut CursorOptions>,
) {
    meadow::sky(&mut commands, &mut meshes, &mut mats, &assets);
    commands.spawn((
        bevy::light::FogVolume {
            density_factor: 0.019,
            scattering: 0.32,
            absorption: 0.14,
            ..default()
        },
        Transform::from_xyz(0., 5., 0.).with_scale(Vec3::new(58., 15., 58.)),
    ));
    world::spawn(&mut commands, &mut meshes, &mut mats, &assets);
    session.trees = forest::spawn(&mut commands, &mut meshes, &mut mats, &assets);
    commands.spawn((
        Name::new("Sea and river"),
        Mesh3d(meshes.add(Plane3d::default().mesh().size(60., 60.))),
        MeshMaterial3d(water.add(Water {
            _scale: 1.,
            panorama: assets.load("mist.png"),
        })),
        NotShadowCaster,
    ));
    commands.spawn((
        bevy::light::VolumetricLight,
        DirectionalLight {
            illuminance: 9200.,
            shadows_enabled: true,
            color: Color::srgb(1., 0.88, 0.7),
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            first_cascade_far_bound: 15.,
            maximum_distance: 72.,
            ..default()
        }
        .build(),
        Transform::from_xyz(18., 32., -75.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        bevy::render::view::Hdr,
        bevy::light::VolumetricFog {
            step_count: 40,
            ambient_intensity: 0.16,
            ..default()
        },
        bevy::post_process::bloom::Bloom {
            intensity: 0.10,
            ..bevy::post_process::bloom::Bloom::NATURAL
        },
        bevy::render::view::NoIndirectDrawing,
        Projection::Perspective(PerspectiveProjection {
            far: 2600.,
            ..default()
        }),
        Msaa::Sample4,
        Transform::from_xyz(-7., world::height(-7., 17.).max(0.) + 1.18, 17.)
            .with_rotation(Quat::from_euler(EulerRot::YXZ, -0.66, -0.114, 0.)),
        DistanceFog {
            color: Color::linear_rgb(0.61, 0.72, 0.8),
            directional_light_color: Color::srgba(1., 0.86, 0.64, 0.55),
            directional_light_exponent: 12.,
            falloff: FogFalloff::Exponential { density: 0.034 },
        },
    ));
    commands.spawn((
        if session.smoke {
            Visibility::Hidden
        } else {
            Visibility::Visible
        },
        Text::new("NĒSOS   /   RIVER MEADOW"),
        TextFont {
            font_size: 16.,
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            top: px(14),
            left: px(14),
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
        "start water.wgsl surf.ogg loop requested | MSAA 4x | shadows 2 cascades 72m | fog exp 0.034"
    );
}
fn walk(
    trunks: Res<Trunks>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
    mut cam: Single<&mut Transform, With<Camera3d>>,
    win: Single<&Window>,
    session: Res<Session>,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    if !win.focused || session.smoke {
        return;
    }
    let (yaw, pitch, _) = cam.rotation.to_euler(EulerRot::YXZ);
    let yaw = yaw - mouse.delta.x * 0.002;
    cam.rotation = Quat::from_euler(
        EulerRot::YXZ,
        yaw,
        (pitch - mouse.delta.y * 0.002).clamp(-1.52, 1.52),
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
    p.x = p.x.clamp(-25., 25.);
    p.z = p.z.clamp(-25., 25.);
    for &(x, z) in &trunks.0 {
        let delta = Vec2::new(p.x - x, p.z - z);
        if delta.length_squared() < 0.55 * 0.55 {
            let push = delta.normalize_or_zero() * 0.55;
            p.x = x + push.x;
            p.z = z + push.y;
        }
    }
    let h = world::height(p.x, p.z);
    if h >= -0.65 || h > world::height(cam.translation.x, cam.translation.z) {
        p.y = h + 1.18;
        cam.translation = p;
    }
}
fn mix_surf(cam: Single<&Transform, With<Camera3d>>, mut sinks: Query<&mut AudioSink>) {
    let p = cam.translation;
    let shore = (1. - (p.x - world::river(p.z)).abs() / 22.).clamp(0., 1.);
    let gain = shore * shore * (3. - 2. * shore);
    for mut sink in &mut sinks {
        sink.set_volume(bevy::audio::Volume::Linear(gain));
    }
}
fn report(
    mut s: ResMut<Session>,
    time: Res<Time<Real>>,
    cam: Single<&Transform, With<Camera3d>>,
    win: Single<&Window>,
    view: Single<&bevy::camera::visibility::VisibleEntities, With<Camera3d>>,
    mut text: Single<&mut Text>,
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
    let label = format!(
        "NĒSOS    {:.0} FPS   {:.1} ms    {} × {}\n{}\nXYZ  {:.1}  {:.1}  {:.1}    trees {}    meshes {}    materials {}\nvisible {} / {}    {:.2} M triangles    surf sinks {}",
        fps,
        1000. / fps,
        win.physical_width(),
        win.physical_height(),
        metrics::read(),
        p.x,
        p.y,
        p.z,
        s.trees,
        meshes.len(),
        mats.len(),
        visible,
        objects.iter().count(),
        indices as f32 / 3e6,
        audio.iter().count()
    );
    text.0 = label.clone();
    let _ = writeln!(
        s.file,
        "t={now:.2} {} forward={:?} surf_gain={:?} visible=[{ids}]",
        label.replace('\n', " | "),
        cam.forward(),
        audio.iter().next().map(|sink| sink.volume())
    );
    if s.smoke && s.samples == 16 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("capture.png"));
    }
    if s.smoke && s.samples >= 21 {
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

fn toggle_hud(keys: Res<ButtonInput<KeyCode>>, mut hud: Single<&mut Visibility, With<Text>>) {
    if keys.just_pressed(KeyCode::F1) {
        **hud = if **hud == Visibility::Hidden {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}
