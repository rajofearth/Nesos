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
#[derive(Component)]
struct Portrait;
fn flag(key: &str) -> bool {
    std::env::args().any(|s| s == key)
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
        .add_systems(Update, (convert, expression, inspect, capture).chain())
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
    let portrait = model.contains("mira/") || flag("--portrait");
    let mut root = c.spawn(SceneRoot(
        a.load(GltfAssetLabel::Scene(0).from_asset(model)),
    ));
    if portrait {
        root.insert(Portrait);
    }
    if flag("--together") {
        let actor = arg("--actor").unwrap_or("artlab/mira/mira.glb".into());
        c.spawn((
            Portrait,
            SceneRoot(a.load(GltfAssetLabel::Scene(0).from_asset(actor))),
            Transform::from_xyz(0.68, 0., 6.2).with_rotation(Quat::from_rotation_y(-0.18)),
        ));
    }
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
    let joined = flag("--together");
    let d = num("--distance", if joined { 0.49 } else { 12. });
    let at = Vec3::new(
        num("--x", if joined { 0.68 } else { 0. }),
        num("--height", if joined { 1.447 } else { 3. }),
        num("--z", if joined { 6.2 } else { 0. }),
    );
    let mut camera = c.spawn((
        Camera3d::default(),
        bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
        Transform::from_translation(
            at + Vec3::new(
                d * num("--angle", if joined { 0.25 } else { 0.36 }),
                d * num("--rise", 0.09),
                d,
            ),
        )
        .looking_at(at, Vec3::Y),
    ));
    if flag("--focus") {
        camera.insert(bevy::post_process::dof::DepthOfField {
            focal_distance: num("--focus-distance", d * 1.05),
            aperture_f_stops: num("--aperture", 1.25),
            max_circle_of_confusion_diameter: 12.,
            ..default()
        });
    }
}
fn convert(
    mut c: Commands,
    q: Query<(Entity, &MeshMaterial3d<StandardMaterial>)>,
    parents: Query<&ChildOf>,
    actors: Query<(), With<Portrait>>,
    src: Res<Assets<StandardMaterial>>,
    mut dst: ResMut<Assets<Paint>>,
    mut cache: Local<std::collections::HashMap<(AssetId<StandardMaterial>, bool), Handle<Paint>>>,
) {
    if std::env::args().any(|a| a == "--plain") {
        return;
    }
    for (e, m) in &q {
        if let Some(base) = src.get(&m.0) {
            let face = parents
                .iter_ancestors(e)
                .any(|parent| actors.contains(parent));
            let h = cache.entry((m.id(), face)).or_insert_with(|| {
                dst.add(ExtendedMaterial {
                    base: base.clone(),
                    extension: Gouache {
                        sun: sun().extend(if face { 2. } else { 1. }),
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
    roots: Query<&SceneRoot>,
    server: Res<AssetServer>,
    time: Res<Time<Real>>,
) {
    if std::env::args().any(|a| a == "--inspect") {
        return;
    }

    for root in &roots {
        if let bevy::asset::LoadState::Failed(error) = server.load_state(root.0.id()) {
            panic!("scene load failed: {error}");
        }
        if !server.is_loaded_with_dependencies(root.0.id()) {
            if time.elapsed_secs() > 20.0 {
                error!(
                    "Timed out loading scene dependencies for {:?}",
                    root.0.path()
                );
                exit.write(AppExit::error());
            }
            return;
        }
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
    mut focus: Query<&mut bevy::post_process::dof::DepthOfField>,
    mut initial: Local<Option<Transform>>,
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
    let home = initial.get_or_insert(**cam);
    if keys.just_pressed(KeyR) {
        **cam = *home;
    }
    let portrait = flag("--together");
    let target = Vec3::new(0.68, 1.447, 6.2);
    if portrait {
        let yaw = axis(ArrowLeft, ArrowRight) * dt;
        let pitch = axis(ArrowDown, ArrowUp) * dt;
        let right = cam.right();
        let rotation = Quat::from_rotation_y(yaw) * Quat::from_axis_angle(*right, pitch);
        cam.rotate_around(target, rotation);
    } else {
        cam.rotate_y(axis(ArrowLeft, ArrowRight) * dt);
        cam.rotate_local_x(axis(ArrowUp, ArrowDown) * dt);
    }
    let step = cam.rotation * Vec3::new(axis(KeyD, KeyA), 0., axis(KeyS, KeyW))
        + Vec3::Y * axis(KeyE, KeyQ);
    cam.translation += step * dt * if portrait { 0.34 } else { 3. };
    if portrait {
        for mut lens in &mut focus {
            lens.focal_distance = cam.translation.distance(target).max(0.1);
        }
    }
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
            m.extension.sun = direction.extend(m.extension.sun.w);
        }
    }
}

// Sparse, reversible smile study in the sculpt's local coordinates.
#[derive(Default)]
struct Smile {
    mesh: Option<Handle<Mesh>>,
    deltas: Vec<(usize, Vec3, Vec3)>,
    weight: f32,
    wanted: bool,
}
fn expression(
    mut state: Local<Smile>,
    actors: Query<(), With<Portrait>>,
    parents: Query<&ChildOf>,
    objects: Query<(Entity, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
) {
    use bevy::mesh::VertexAttributeValues::Float32x3;
    if state.mesh.is_none() {
        if !flag("--together") || arg("--actor").is_some() {
            return;
        }
        let Some((_, handle)) = objects
            .iter()
            .find(|(e, _)| parents.iter_ancestors(*e).any(|a| actors.contains(a)))
        else {
            return;
        };
        let Some(Float32x3(points)) = meshes
            .get(&handle.0)
            .and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION))
        else {
            return;
        };
        for (i, &p) in points.iter().enumerate() {
            let pos = Vec3::from_array(p);
            let x = pos.x * 1500.;
            let y = 320. + (1.48 - pos.y) * 1500.;
            if pos.z < -0.022 || !(285.0..470.0).contains(&y) || x.abs() > 90. {
                continue;
            }
            let g = |a: f32, b: f32, w: f32, h: f32| {
                (-((x.abs() - a) / w).powi(2) - ((y - b) / h).powi(2)).exp()
            };
            let corner = g(40., 415., 28., 25.) * (1. + 0.13 * (x / 18.).tanh());
            let cheek = g(52., 360., 27., 30.);
            let lid = g(48., 328., 27., 7.);
            let delta = Vec3::new(
                (x / 18.).tanh() * 3.6 * corner,
                8.2 * corner + 3.8 * cheek + 0.75 * lid + 1.4 * g(0., 415., 17., 15.),
                3. * cheek - 1.7 * corner,
            ) / 1500.;
            if delta.length_squared() > 1e-12 {
                state.deltas.push((i, pos, delta));
            }
        }
        state.mesh = Some(handle.0.clone());
        state.wanted = flag("--smile");
    }
    if keys.just_pressed(KeyCode::Space) {
        state.wanted = !state.wanted;
    }
    let target = if state.wanted { 1. } else { 0. };
    if target == state.weight {
        return;
    }
    state.weight = if flag("--inspect") {
        state.weight
            + (target - state.weight).clamp(-time.delta_secs() * 2.2, time.delta_secs() * 2.2)
    } else {
        target
    };
    let t = state.weight * state.weight * (3. - 2. * state.weight);
    if let Some(Float32x3(points)) = meshes
        .get_mut(state.mesh.as_ref().unwrap())
        .and_then(|m| m.attribute_mut(Mesh::ATTRIBUTE_POSITION))
    {
        for &(i, p, d) in &state.deltas {
            points[i] = (p + d * t).to_array();
        }
    }
}
