#[path = "artlab/walk.rs"]
mod walk;

#[derive(Resource, Default)]
struct Review {
    sample: u32,
    walking: bool,
    elapsed: f32,
}

fn review_clock(mut review: ResMut<Review>, keys: Res<ButtonInput<KeyCode>>, time: Res<Time>) {
    if keys.just_pressed(KeyCode::KeyG) {
        review.walking = !review.walking;
    }
    review.elapsed = if flag("--turntable") {
        0.
    } else if flag("--reel") {
        review.sample as f32 / 24.
    } else if flag("--inspect") {
        time.elapsed_secs()
    } else {
        arg("--phase").and_then(|s| s.parse().ok()).unwrap_or(0.)
    };
}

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
    #[uniform(101)]
    gaze: Vec4,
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
                .set(bevy::render::RenderPlugin {
                    // A cold pipeline can finish after a timed screenshot.
                    synchronous_pipeline_compilation: !flag("--inspect"),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: std::env::current_dir()
                        .unwrap()
                        .join("assets")
                        .canonicalize()
                        .unwrap_or_else(|_| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets"))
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
        .insert_resource(Review {
            walking: flag("--walk"),
            ..default()
        })
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                review_clock,
                orbit_proof,
                convert,
                expression,
                fitted_expression,
                fitted_pose,
                inspect,
                capture,
            )
                .chain(),
        )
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
    } else if flag("--studio") {
        Color::srgb(0.862, 0.883, 0.875)
    } else if flag("--paper") {
        Color::srgb(0.995, 0.969, 0.924)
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
            Transform::from_xyz(0.68, 0., 6.2).with_rotation(Quat::from_rotation_y(0.08)),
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
    let full = flag("--figure");
    let d = num(
        "--distance",
        if full {
            2.28
        } else if joined {
            0.49
        } else {
            12.
        },
    );
    let at = Vec3::new(
        num("--x", if joined { 0.68 } else { 0. }),
        num(
            "--height",
            if full {
                0.80
            } else if joined {
                1.447
            } else {
                3.
            },
        ),
        num("--z", if joined { 6.2 } else { 0. }),
    );
    let offset = d * Vec3::new(
        num(
            "--angle",
            if full {
                0.
            } else if joined {
                0.25
            } else {
                0.36
            },
        ),
        num("--rise", if full { 0.025 } else { 0.09 }),
        1.,
    );
    // A constant lens and orbit radius make silhouettes comparable across views.
    let offset = if arg("--yaw").is_some() {
        Quat::from_rotation_y(num("--yaw", 0.).to_radians())
            * Vec3::new(0., d * num("--rise", 0.), d)
    } else {
        offset
    };
    let camera_distance = offset.length();
    let mut camera = c.spawn((
        Camera3d::default(),
        bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
        Transform::from_translation(at + offset).looking_at(at, Vec3::Y),
    ));
    if let Some(span) = arg("--span")
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| *v > 0.)
    {
        camera.insert(Projection::Orthographic(OrthographicProjection {
            scaling_mode: bevy::camera::ScalingMode::FixedVertical {
                viewport_height: span,
            },
            ..OrthographicProjection::default_3d()
        }));
    }
    if flag("--focus") {
        camera.insert(bevy::post_process::dof::DepthOfField {
            focal_distance: num("--focus-distance", camera_distance),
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
    names: Query<&Name>,
    src: Res<Assets<StandardMaterial>>,
    mut dst: ResMut<Assets<Paint>>,
    mut cache: Local<std::collections::HashMap<(AssetId<StandardMaterial>, u8), Handle<Paint>>>,
) {
    if std::env::args().any(|a| a == "--plain") {
        return;
    }
    for (e, m) in &q {
        if let Some(base) = src.get(&m.0) {
            let face = parents
                .iter_ancestors(e)
                .any(|parent| actors.contains(parent));
            let head = face
                && parents
                    .iter_ancestors(e)
                    .any(|a| names.get(a).is_ok_and(|n| n.as_str() == "MiraHead"));
            let eye = face
                && parents
                    .iter_ancestors(e)
                    .any(|a| names.get(a).is_ok_and(|n| n.starts_with("MiraEye")));
            let hair = face
                && parents
                    .iter_ancestors(e)
                    .any(|a| names.get(a).is_ok_and(|n| n.as_str() == "Hair strands"));
            let complexion = face
                && parents
                    .iter_ancestors(e)
                    .any(|a| names.get(a).is_ok_and(|n| n.as_str() == "MiraSkin"));
            let mode = if eye {
                4
            } else if hair {
                5
            } else if complexion && flag("--studio") {
                7
            } else if complexion {
                6
            } else {
                1 + face as u8 + head as u8
            };
            let h = cache.entry((m.id(), mode)).or_insert_with(|| {
                dst.add(ExtendedMaterial {
                    base: base.clone(),
                    extension: Gouache {
                        sun: sun().extend(mode as f32),
                        gaze: Vec4::ZERO,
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
    mut review: ResMut<Review>,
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
    let shot = if flag("--proof") { 28 } else { 130 };
    if let Some(folder) = arg("--reel") {
        let count = arg("--frames")
            .and_then(|x| x.parse().ok())
            .unwrap_or(96u32);
        if *frame >= shot && review.sample < count {
            c.spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("{folder}/{:04}.png", review.sample)));
            review.sample += 1;
        }
        if *frame > shot + count + 18 {
            exit.write(AppExit::Success);
        }
        return;
    }
    if *frame == shot {
        assert!(q.iter().count() > 1, "model missing");
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(
            arg("--out").unwrap_or("target/pigment.png".into()),
        ));
    }
    if *frame > shot + 20 {
        exit.write(AppExit::Success);
    }
}

fn inspect(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut cam: Single<&mut Transform, (With<Camera3d>, Without<DirectionalLight>)>,
    mut lens: Single<&mut Projection, With<Camera3d>>,
    mut lamp: Single<(&mut DirectionalLight, &mut Transform), Without<Camera3d>>,
    mut paint: ResMut<Assets<Paint>>,
    mut focus: Query<&mut bevy::post_process::dof::DepthOfField>,
    mut initial: Local<Option<(Transform, bool)>>,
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
    let (home, full) = initial.get_or_insert_with(|| (**cam, flag("--figure")));
    if keys.just_pressed(KeyR) {
        **cam = *home;
        *full = flag("--figure");
    }
    let portrait = flag("--together") || flag("--portrait");
    let toggle = portrait && keys.just_pressed(KeyF);
    if toggle {
        *full = !*full;
    }
    let target = if flag("--together") {
        Vec3::new(0.68, if *full { 0.80 } else { 1.447 }, 6.2)
    } else {
        Vec3::new(0., if *full { 0.8 } else { 1.443 }, 0.)
    };
    if portrait && (toggle || keys.just_pressed(KeyR)) {
        if let Projection::Orthographic(ortho) = &mut **lens {
            ortho.scaling_mode = bevy::camera::ScalingMode::FixedVertical {
                viewport_height: if *full { 1.81 } else { 0.382 },
            };
        }
    }
    if toggle {
        let distance = if matches!(&**lens, Projection::Orthographic(_)) {
            3.
        } else if *full {
            2.28
        } else {
            0.49
        };
        cam.translation = target - cam.forward() * distance;
    }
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
    cam.translation += step
        * dt
        * if portrait && *full {
            1.5
        } else if portrait {
            0.34
        } else {
            3.
        };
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
    deltas: Vec<(usize, Vec3, Vec3, f32)>,
    blink: f32,
    weight: f32,
    wanted: bool,
}
fn expression(
    mut state: Local<Smile>,
    mut paint: ResMut<Assets<Paint>>,
    mut pivots: Query<(Entity, &Name, &mut Transform)>,
    parents: Query<&ChildOf>,
    objects: Query<(Entity, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
) {
    use bevy::mesh::VertexAttributeValues::{Float32x2, Float32x3};
    if state.mesh.is_none() {
        if !flag("--together") && !arg("--model").is_some_and(|p| p.contains("mira/")) {
            return;
        }
        let Some((_, handle)) = objects.iter().find(|(e, _)| {
            parents.iter_ancestors(*e).any(|a| {
                pivots
                    .get(a)
                    .is_ok_and(|(_, n, _)| n.as_str() == "MiraHead")
            })
        }) else {
            return;
        };
        let Some(Float32x3(points)) = meshes
            .get(&handle.0)
            .and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION))
        else {
            return;
        };
        let Some(Float32x2(uv)) = meshes
            .get(&handle.0)
            .and_then(|m| m.attribute(Mesh::ATTRIBUTE_UV_0))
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
            let corner = g(38., 414., 25., 21.) * (1. + 0.13 * (x / 18.).tanh());
            let cheek = g(55., 357., 30., 29.);
            let lid = g(49., 330., 26., 8.);
            // The two lip rims share a position at rest. The recessed
            // mouth strip interpolates their motion through its own UVs.
            let [u, v] = uv[i];
            let seam = 415. - 1.5 * (-((x.abs() - 10.) / 6.).powi(2)).exp() + 0.8 * (x / 14.).sin();
            let lower = if u > 0.84 && (0.75..0.83).contains(&v) {
                ((v * 1536. - 1160.) / 110.).clamp(0., 1.)
            } else {
                (v * 626. + 166. > seam) as u8 as f32
            };
            let open = (1. - (x / 37.).powi(2)).max(0.).powf(1.3)
                * (-((y - seam) / if lower > 0.5 { 34. } else { 12. }).powi(2)).exp();
            let delta = Vec3::new(
                (x / 18.).tanh() * 3.6 * corner,
                9.8 * corner + 5.6 * cheek + 1.8 * lid + (4.0 - 12.0 * lower) * open,
                3. * cheek - 1.7 * corner,
            ) / 1500.;
            let t = ((x.abs() - 49.) / 26.).clamp(-1., 1.);
            let arch = (1. - t * t).powf(0.72);
            let seam = 324.5 - 3. * t;
            let falloff = 1. - (((y - seam).abs() - 10.) / 19.).clamp(0., 1.);
            let falloff = falloff * falloff * (3. - 2. * falloff);
            let lid_delta = (y - seam) * falloff * (arch * 3.).min(1.) / 1500.;
            if delta.length_squared() > 1e-12 || lid_delta != 0. {
                state.deltas.push((i, pos, delta, lid_delta));
            }
        }
        state.mesh = Some(handle.0.clone());
        state.wanted = flag("--smile");
    }
    if keys.just_pressed(KeyCode::Space) {
        state.wanted = !state.wanted;
    }
    let target = if state.wanted { 1. } else { 0. };
    let live = flag("--inspect");
    let seconds = if live {
        time.elapsed_secs()
    } else {
        arg("--phase").and_then(|s| s.parse().ok()).unwrap_or(0.)
    };
    let pulse = |start: f32| {
        let phase = seconds % 9.7 - start;
        let v = if phase < 0.085 {
            phase / 0.085
        } else {
            1. - (phase - 0.085) / 0.145
        };
        let k = v.clamp(0., 1.);
        k * k * (3. - 2. * k)
    };
    let blink = pulse(2.12).max(pulse(5.49)).max(pulse(8.91));
    let ease = |at: f32| {
        let t = ((seconds % 9.7 - at) / 0.12).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let glance = ease(2.14) - ease(3.23) - 0.58 * (ease(6.76) - ease(7.22));
    // The eyes lead a smaller turn around the base of the neck.
    let breath = (seconds * 1.58).sin();
    let follow = ease(2.26) - ease(3.37) - 0.58 * (ease(6.87) - ease(7.35));
    for (_, name, mut pivot) in &mut pivots {
        if name.as_str() == "MiraHead" {
            pivot.rotation = Quat::from_euler(
                EulerRot::YXZ,
                0.104 * follow,
                0.012 * breath + 0.02 * follow,
                -0.026 * follow,
            );
        }
    }
    for (_, mat) in paint.iter_mut() {
        if mat.extension.sun.w > 2.5 {
            mat.extension.gaze = Vec4::new(glance * 5.4, glance.abs() * 1.4, blink, 0.);
        }
    }
    if target == state.weight && state.blink == blink {
        return;
    }
    state.blink = blink;
    state.weight = if live {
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
        for &(i, p, d, dy) in &state.deltas {
            points[i] = (p + d * t + Vec3::Y * dy * blink).to_array();
        }
    }
}

// Humanoit review builds use sparse CPU shapes on adapters where skinned
// morph draws disappear. The source GLB retains the complete expression set.
#[derive(Default)]
struct FittedFace {
    parts: std::collections::HashMap<String, Vec<(usize, [Vec3; 4])>>,
    smile: bool,
    weight: f32,
}

fn fitted_expression(
    mut state: Local<FittedFace>,
    review: Res<Review>,
    objects: Query<(&Mesh3d, &ChildOf)>,
    names: Query<&Name>,
    mut meshes: ResMut<Assets<Mesh>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut loaded: Local<bool>,
) {
    if !*loaded {
        *loaded = true;
        let Some(path) = arg("--shapes") else { return };
        let bytes = std::fs::read(path).expect("read fitted face shapes");
        assert_eq!(bytes.len() % 56, 0);
        for row in bytes.chunks_exact(56) {
            let word = |i: usize| u32::from_le_bytes(row[i * 4..i * 4 + 4].try_into().unwrap());
            let vectors = std::array::from_fn(|i| {
                Vec3::from_array(std::array::from_fn(|j| f32::from_bits(word(2 + i * 3 + j))))
            });
            state
                .parts
                .entry(format!("MiraMorph{}", word(0)))
                .or_default()
                .push((word(1) as usize, vectors));
        }
        state.smile = flag("--smile");
    }
    if state.parts.is_empty() {
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        state.smile = !state.smile;
    }
    let live = flag("--inspect");
    let t = review.elapsed;
    let target = if flag("--performance") {
        0.10 + 0.52 * (0.5 - 0.5 * (t * std::f32::consts::FRAC_PI_2).cos())
    } else if state.smile {
        0.62
    } else {
        0.025
    };
    state.weight = if live {
        state.weight + (target - state.weight) * (1. - (-7. * time.delta_secs()).exp())
    } else {
        target
    };
    let phase = t.rem_euclid(4.8) - 1.6;
    let blink = if phase < 0.085 {
        phase / 0.085
    } else {
        1. - (phase - 0.085) / 0.145
    }
    .clamp(0., 1.);
    let glance = (t * 1.7).sin().max(0.) * 0.28;
    for (handle, parent) in &objects {
        let Ok(name) = names.get(parent.parent()) else {
            continue;
        };
        if !name.starts_with("Mira") {
            continue;
        }
        let part = name
            .as_str()
            .replace("MiraEye", "MiraMorph")
            .replace("MiraSkin", "MiraMorph0");
        let Some(rows) = state.parts.get(&part) else {
            continue;
        };
        let Some(mesh) = meshes.get_mut(&handle.0) else {
            continue;
        };
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        else {
            continue;
        };
        for &(i, [rest, lid, smile, gaze]) in rows {
            if let Some(point) = points.get_mut(i) {
                *point = (rest + lid * blink + smile * state.weight + gaze * glance).to_array();
            }
        }
    }
}

// The Tide rig uses X along the bone. Rotate from the imported bind frame
// each update so inspect mode and fixed-time review shots use the same pose.
fn fitted_pose(
    mut joints: Query<(Entity, &Name, &mut Transform)>,
    mut bind: Local<std::collections::HashMap<Entity, Transform>>,
    review: Res<Review>,
) {
    if !flag("--shapes") || flag("--bind") {
        return;
    }
    let t = review.elapsed;
    let moving =
        !flag("--turntable") && (flag("--inspect") || flag("--reel") || arg("--phase").is_some());
    let breath = (t * 1.7).sin();
    let w = std::f32::consts::FRAC_PI_2;
    let follow = (t * w).sin();
    // Steady-state response of the free hair lengths to sinusoidal skull yaw.
    // Subtract the parent motion because this joint is already under the head.
    let lag = |frequency: f32| {
        let ratio = frequency / 9.8;
        let real = 1. - ratio * ratio;
        let imag = 2. * 0.64 * ratio;
        (frequency * t - imag.atan2(real)).sin() / real.hypot(imag) - (frequency * t).sin()
    };

    for (e, name, mut tr) in &mut joints {
        let Some(bone) = name.strip_prefix("mixamorig") else {
            continue;
        };
        let turn = match bone {
            "LeftArm" => Quat::from_rotation_y(0.373 + 0.012 * breath),
            "RightArm" => Quat::from_rotation_y(0.338 - 0.008 * breath),
            "LeftForeArm" => Quat::from_rotation_z(0.395),
            "RightForeArm" => Quat::from_rotation_z(0.345),
            "Head" if moving => {
                Quat::from_rotation_x(-0.215 * follow)
                    * Quat::from_rotation_y(0.045 * follow)
                    * Quat::from_rotation_z(0.023 * breath)
            }
            "Neck" if moving => Quat::from_rotation_x(-0.091 * follow),
            "Spine2" if moving => Quat::from_rotation_z(0.008 * breath),
            "HairSwing" if moving => {
                let sway = if review.walking {
                    0.06 * lag(5.325)
                } else {
                    0.
                };
                Quat::from_rotation_x(-0.306 * lag(w) + sway)
                    * Quat::from_rotation_y(0.018 * breath)
            }
            _ if bone.contains("Hand") && !bone.contains("Thumb") && bone.ends_with('2') => {
                Quat::from_rotation_z(0.12 + 0.025 * breath)
            }
            _ => Quat::IDENTITY,
        };
        let home = bind.entry(e).or_insert(*tr);
        let (swing, shift) = if review.walking {
            walk::offset(bone, t)
        } else {
            (Quat::IDENTITY, Vec3::ZERO)
        };
        tr.rotation = home.rotation * turn * swing;
        tr.translation = home.translation + shift;
    }
}

fn orbit_proof(
    review: Res<Review>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut start: Local<Option<Transform>>,
) {
    if !flag("--turntable") {
        return;
    }
    let home = *start.get_or_insert(**camera);
    let height = arg("--height")
        .and_then(|s| s.parse().ok())
        .unwrap_or(1.443);
    let target = Vec3::Y * height;
    **camera = home;
    camera.rotate_around(
        target,
        Quat::from_rotation_y(review.sample as f32 * std::f32::consts::FRAC_PI_4),
    );
}
