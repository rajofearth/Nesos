use bevy::{
    input::mouse::AccumulatedMouseMotion,
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster},
    prelude::*,
    render::{
        render_resource::AsBindGroup,
        view::screenshot::{Screenshot, save_to_disk},
    },
    shader::ShaderRef,
    window::{CursorGrabMode, CursorOptions, PresentMode},
};
mod mira;
mod quay;
mod ship;
mod village;
type Point = [f32; 3];
#[derive(Default)]
struct Studio(Option<Mesh>);
impl Studio {
    fn add(&mut self, mesh: Mesh, p: Point, size: Point, q: Quat, c: u32) {
        let mut mesh = mesh.transformed_by(Transform {
            translation: p.into(),
            rotation: q,
            scale: size.into(),
        });
        let tint = Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
            .to_linear()
            .to_f32_array();
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![tint; mesh.count_vertices()]);
        if let Some(batch) = self.0.as_mut() {
            batch.merge(&mesh).unwrap()
        } else {
            self.0 = Some(mesh)
        }
    }
    fn box_at(&mut self, p: Point, d: Point, c: u32) {
        self.block(p, d, [0.; 3], c)
    }
    fn block(&mut self, p: Point, d: Point, [x, y, z]: Point, c: u32) {
        self.add(
            Cuboid::default().into(),
            p,
            d,
            Quat::from_euler(EulerRot::XYZ, x, y, z),
            c,
        )
    }
    fn ball(&mut self, p: Point, d: Point, c: u32) {
        self.oval(p, d, [0.; 3], c)
    }
    fn oval(&mut self, p: Point, d: Point, [x, y, z]: Point, c: u32) {
        self.add(
            Sphere::new(0.5).mesh().uv(20, 12),
            p,
            d,
            Quat::from_euler(EulerRot::XYZ, x, y, z),
            c,
        )
    }
    fn rod(&mut self, a: Point, b: Point, r: f32, c: u32) {
        let v = Vec3::from(b) - Vec3::from(a);
        if v.length() < 0.0001 {
            return;
        }
        self.add(
            Cylinder::new(r, v.length()).mesh().resolution(12).build(),
            (Vec3::from(a) + v * 0.5).into(),
            [1.; 3],
            Quat::from_rotation_arc(Vec3::Y, v.normalize()),
            c,
        )
    }
}
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct Coast {
    #[uniform(0)]
    kind: f32,
}
impl Material for Coast {
    fn fragment_shader() -> ShaderRef {
        "homecoming.wgsl".into()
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
pub fn run() {
    App::new()
        .add_plugins((
            DefaultPlugins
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
                        title: "Nēsos / Homecoming".into(),
                        resolution: (1280, 720).into(),
                        present_mode: PresentMode::AutoNoVsync,
                        ..default()
                    }),
                    ..default()
                }),
            MaterialPlugin::<Coast>::default(),
        ))
        .insert_resource(AmbientLight {
            brightness: 920.,
            color: Color::srgb(0.87, 0.92, 1.),
            ..default()
        })
        .insert_resource(DirectionalLightShadowMap { size: 2048 })
        .add_systems(Startup, setup)
        .add_systems(Update, (drive, capture).chain())
        .run();
}
fn setup(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut coast: ResMut<Assets<Coast>>,
) {
    let paint = mats.add(StandardMaterial {
        perceptual_roughness: 0.83,
        reflectance: 0.22,
        ..default()
    });
    for make in [ship::build, village::build, mira::build, quay::build] {
        let mut s = Studio::default();
        make(&mut s);
        if let Some(mesh) = s.0 {
            cmd.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint.clone())));
        }
    }
    cmd.spawn((
        Mesh3d(meshes.add(Sphere::new(420.).mesh().uv(32, 20))),
        MeshMaterial3d(coast.add(Coast { kind: 1. })),
        NotShadowCaster,
    ));
    cmd.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(800., 800.))),
        MeshMaterial3d(coast.add(Coast { kind: 0. })),
        Transform::from_xyz(0., -1.22, 0.),
        NotShadowCaster,
    ));
    cmd.spawn((
        DirectionalLight {
            illuminance: 13000.,
            shadows_enabled: true,
            color: Color::srgb(1., 0.91, 0.79),
            ..default()
        },
        Transform::from_xyz(-5., 8., 5.).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            first_cascade_far_bound: 10.,
            maximum_distance: 60.,
            ..default()
        }
        .build(),
    ));
    cmd.spawn((
        PointLight {
            intensity: 24000.,
            range: 4.,
            radius: 0.8,
            color: Color::srgb(1., 0.86, 0.73),
            ..default()
        },
        Transform::from_xyz(1.77, 2.1, -1.51),
    ));
    cmd.spawn((
        Camera3d::default(),
        view(0),
        Msaa::Sample4,
        Projection::Perspective(PerspectiveProjection {
            fov: 53f32.to_radians(),
            ..default()
        }),
    ));
}
fn view(i: usize) -> Transform {
    let (p, t) = match i {
        1 => ([7.86, 1.47, 5.92], [7.16, 1.56, -2.]),
        2 => ([9.9, 1.47, 3.6], [2.8, 1.05, -0.9]),
        _ => ([1.77, 1.29, -1.71], [2.85, 1.44, -2.99]),
    };
    Transform::from_translation(p.into()).looking_at(t.into(), Vec3::Y)
}
fn floor(x: f32, z: f32) -> Option<f32> {
    if (-1.44..=2.67).contains(&x) && z.abs() <= 9.65 && (x - 2.53).hypot(z + 3.) > 0.55 {
        Some(0.)
    } else if (2.67..=5.28).contains(&x) && z.abs() < 0.74 {
        Some(-0.1 * (x - 3.).clamp(0., 2.))
    } else if (5.25..=11.5).contains(&x)
        && (-15.6..=9.6).contains(&z)
        && !(x > 8.45 && z < -13.)
        && !(x < 5.65 && [-13., -7.4, 3.6, 7.8].iter().any(|b| (z - b).abs() < 0.4))
        && !(x > 9.4 && (-6.6..=-2.4).contains(&z))
    {
        Some(-0.2)
    } else {
        None
    }
}
fn walk(p: &mut Vec3, delta: Vec3) {
    let n = (delta.length() / 0.06).ceil().max(1.) as usize;
    for _ in 0..n {
        for d in [Vec3::X * delta.x, Vec3::Z * delta.z] {
            let q = *p + d / n as f32;
            if let Some(h) = floor(q.x, q.z) {
                *p = q;
                p.y = h + 1.67;
            }
        }
    }
}
fn drive(
    mut cam: Single<&mut Transform, With<Camera3d>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    mut cursor: Single<&mut CursorOptions>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
) {
    if std::env::args().any(|a| a == "--bench") {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        if cursor.visible {
            exit.write(AppExit::Success);
        }
        cursor.visible = true;
        cursor.grab_mode = CursorGrabMode::None;
    }
    if buttons.just_pressed(MouseButton::Left) {
        cursor.visible = false;
        cursor.grab_mode = CursorGrabMode::Locked;
    }
    for (i, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
        .into_iter()
        .enumerate()
    {
        if keys.just_pressed(key) {
            **cam = view(i)
        }
    }
    let (mut yaw, mut pitch, _) = cam.rotation.to_euler(EulerRot::YXZ);
    if !cursor.visible {
        yaw -= mouse.delta.x * 0.0023;
        pitch -= mouse.delta.y * 0.0023;
    }
    let axis = |a, b| keys.pressed(a) as i32 as f32 - keys.pressed(b) as i32 as f32;
    yaw += axis(KeyCode::ArrowLeft, KeyCode::ArrowRight) * time.delta_secs() * 1.6;
    cam.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch.clamp(-1.48, 1.48), 0.);
    let d = Vec3::new(
        axis(KeyCode::KeyD, KeyCode::KeyA),
        0.,
        axis(KeyCode::KeyS, KeyCode::KeyW),
    )
    .normalize_or_zero();
    if d != Vec3::ZERO || keys.just_pressed(KeyCode::Space) {
        walk(
            &mut cam.translation,
            Quat::from_rotation_y(yaw) * d * time.delta_secs() * 2.65,
        );
    }
}
fn capture(
    mut cmd: Commands,
    mut cam: Single<&mut Transform, With<Camera3d>>,
    mut frame: Local<usize>,
    mut times: Local<Vec<f64>>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
) {
    if !std::env::args().any(|a| a == "--bench") {
        return;
    }
    *frame += 1;
    let k = *frame % 360;
    if k == 1 && *frame < 1080 {
        **cam = view(*frame / 360);
    }
    if k == 24 && *frame < 1080 {
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!(
                "target/homecoming-{}.png",
                *frame / 360
            )));
    }
    if k >= 60 {
        times.push(time.delta_secs_f64() * 1000.);
    }
    if k == 0 && *frame <= 1080 {
        times.sort_by(f64::total_cmp);
        println!(
            "view {} frames {} avg fps {:.1} median {:.2} ms p95 {:.2} ms",
            *frame / 360,
            times.len(),
            1000. * times.len() as f64 / times.iter().sum::<f64>(),
            times[times.len() / 2],
            times[times.len() * 95 / 100]
        );
        times.clear();
    }
    // Walk the same route with the player collision solver after timing each still.
    if *frame == 1080 {
        **cam = view(0);
        cam.rotation = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    }
    if *frame > 1080 {
        let f = *frame - 1080;
        let delta = match f {
            1..=57 => Vec3::Z,
            58..=257 => Vec3::X,
            258..=457 => -Vec3::X,
            _ => -Vec3::Z,
        };
        walk(&mut cam.translation, delta * 0.03);
        if f == 257 {
            assert!((cam.translation - Vec3::new(7.77, 1.47, 0.)).length() < 0.01);
            println!("Reached quay {:?}", cam.translation);
        }
        if f == 514 {
            assert!((cam.translation - Vec3::new(1.77, 1.67, -1.71)).length() < 0.01);
            println!("Returned to deck {:?}", cam.translation);
            exit.write(AppExit::Success);
        }
    }
}
#[test]
fn boarding() {
    let mut p = Vec3::ZERO;
    walk(&mut p, Vec3::X * 7.);
    assert!((p.y - 1.47).abs() < 0.001);
    walk(&mut p, -Vec3::X * 7.);
    assert!(p.x.abs() < 0.001);
    walk(&mut p, -Vec3::Z * 5.);
    walk(&mut p, Vec3::X * 10.);
    assert!((2.59..2.68).contains(&p.x));
}

#[test]
fn blocked_areas_and_ramp() {
    for (x, z) in [
        (2.53, -3.),
        (3.8, 1.),
        (10., -4.),
        (5.29, 3.6),
        (0., 10.),
        (10., -14.),
    ] {
        assert!(floor(x, z).is_none());
    }
    for (x, h) in [(3., 0.), (4., -0.1), (5., -0.2)] {
        assert!((floor(x, 0.).unwrap() - h).abs() < 0.001);
    }
    let mut p = Vec3::ZERO;
    walk(&mut p, Vec3::Z * 30.);
    assert!(p.z > 9.55 && p.z <= 9.65);
    walk(&mut p, -Vec3::Z * 30.);
    assert!(p.z < -9.55 && p.z >= -9.65);
}
