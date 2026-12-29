use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::{
        render_resource::AsBindGroup,
        view::screenshot::{Screenshot, save_to_disk},
    },
    shader::ShaderRef,
    window::WindowResolution,
};
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
struct Gouache {
    #[uniform(100)]
    sun: Vec4,
}
impl MaterialExtension for Gouache {
    fn fragment_shader() -> ShaderRef {
        "artlab/gouache.wgsl".into()
    }
}
type Paint = ExtendedMaterial<StandardMaterial, Gouache>;
fn arg(key: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != key).nth(1)
}
fn sun() -> Vec3 {
    match arg("--light").as_deref() {
        Some("dusk") => Vec3::new(5., 1.4, 1.),
        Some("shade") => Vec3::new(3., 5., -4.),
        _ => Vec3::new(-4., 6., 3.),
    }
    .normalize()
}
fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: std::env::current_dir()
                        .unwrap()
                        .join("assets")
                        .display()
                        .to_string(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Nēsos | Pigment study".into(),
                        resolution: WindowResolution::new(1440, 960),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins(MaterialPlugin::<Paint>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, (convert, inspect, capture).chain())
        .run();
}
fn setup(
    mut c: Commands,
    a: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let dusk = arg("--light").as_deref() == Some("dusk");
    c.insert_resource(ClearColor(if dusk {
        Color::srgb(0.93, 0.68, 0.53)
    } else {
        Color::srgb(0.55, 0.75, 0.88)
    }));
    c.insert_resource(AmbientLight {
        color: Color::srgb(0.74, 0.83, 1.),
        brightness: 480.,
        ..default()
    });
    c.spawn((
        DirectionalLight {
            illuminance: if dusk { 6000. } else { 11500. },
            color: if dusk {
                Color::srgb(1., 0.59, 0.32)
            } else {
                Color::srgb(1., 0.91, 0.77)
            },
            shadows_enabled: true,
            ..default()
        },
        Transform::from_translation(sun() * 20.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let model = arg("--model").unwrap_or("artlab/house/house.glb".into());
    c.spawn(SceneRoot(
        a.load(GltfAssetLabel::Scene(0).from_asset(model)),
    ));
    c.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(100., 100.))),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color: Color::srgb(0.77, 0.69, 0.54),
            perceptual_roughness: 0.95,
            ..default()
        })),
        Transform::from_xyz(0., -0.015, 0.),
    ));
    let num = |flag, default| {
        arg(flag)
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(default)
    };
    let d = num("--distance", 12.);
    let at = Vec3::new(num("--x", 0.), num("--height", 3.), num("--z", 0.));
    c.spawn((
        Camera3d::default(),
        bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
        Transform::from_translation(
            at + Vec3::new(d * num("--angle", 0.36), d * num("--rise", 0.09), d),
        )
        .looking_at(at, Vec3::Y),
    ));
}
fn convert(
    mut c: Commands,
    q: Query<(Entity, &MeshMaterial3d<StandardMaterial>)>,
    src: Res<Assets<StandardMaterial>>,
    mut dst: ResMut<Assets<Paint>>,
    mut cache: Local<std::collections::HashMap<AssetId<StandardMaterial>, Handle<Paint>>>,
) {
    if std::env::args().any(|a| a == "--plain") {
        return;
    }
    for (e, m) in &q {
        if let Some(base) = src.get(&m.0) {
            let h = cache.entry(m.id()).or_insert_with(|| {
                dst.add(ExtendedMaterial {
                    base: base.clone(),
                    extension: Gouache {
                        sun: sun().extend(1.),
                    },
                })
            });
            c.entity(e)
                .remove::<MeshMaterial3d<StandardMaterial>>()
                .insert(MeshMaterial3d(h.clone()));
        }
    }
}
fn capture(
    mut c: Commands,
    mut frame: Local<u32>,
    mut exit: MessageWriter<AppExit>,
    q: Query<&Mesh3d>,
) {
    if std::env::args().any(|a| a == "--inspect") {
        return;
    }
    *frame += 1;
    if *frame == 65 {
        assert!(q.iter().count() > 1, "model missing");
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(
            arg("--out").unwrap_or("target/pigment.png".into()),
        ));
    }
    if *frame > 90 {
        exit.write(AppExit::Success);
    }
}

fn inspect(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut cam: Single<&mut Transform, (With<Camera3d>, Without<DirectionalLight>)>,
    mut lamp: Single<(&mut DirectionalLight, &mut Transform), Without<Camera3d>>,
    mut paint: ResMut<Assets<Paint>>,
    mut exit: MessageWriter<AppExit>,
) {
    if !std::env::args().any(|a| a == "--inspect") {
        return;
    }
    use KeyCode::*;
    if keys.just_pressed(Escape) {
        exit.write(AppExit::Success);
    }
    let axis = |a, b| keys.pressed(a) as i32 as f32 - keys.pressed(b) as i32 as f32;
    let dt = time.delta_secs().min(0.05);
    cam.rotate_y(axis(ArrowLeft, ArrowRight) * dt);
    cam.rotate_local_x(axis(ArrowUp, ArrowDown) * dt);
    let step = cam.rotation * Vec3::new(axis(KeyD, KeyA), 0., axis(KeyS, KeyW))
        + Vec3::Y * axis(KeyE, KeyQ);
    cam.translation += step * dt * 3.;
    let dusk = keys.just_pressed(Digit2);
    if dusk || keys.just_pressed(Digit1) {
        let direction = if dusk {
            Vec3::new(5., 1.4, 1.)
        } else {
            Vec3::new(-4., 6., 3.)
        }
        .normalize();
        *lamp.1 = Transform::from_translation(direction * 20.).looking_at(Vec3::ZERO, Vec3::Y);
        lamp.0.illuminance = if dusk { 6000. } else { 11500. };
        lamp.0.color = if dusk {
            Color::srgb(1., 0.59, 0.32)
        } else {
            Color::srgb(1., 0.91, 0.77)
        };
        for (_, m) in paint.iter_mut() {
            m.extension.sun = direction.extend(1.);
        }
    }
}
