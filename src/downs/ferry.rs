//! A small coastal passenger launch. The bow points along local +X.
use super::rescue::Signal;
use bevy::prelude::*;

#[derive(Component)]
pub struct Launch;

fn hull() -> Mesh {
    let mut points = Vec::new();
    let stations = [
        (-6., 1.48, 1.03),
        (-4., 1.85, 1.),
        (1., 1.97, 1.),
        (3.8, 1.65, 1.18),
        (5.7, 0.82, 1.5),
        (6.6, 0.02, 1.72),
    ];
    let rings: Vec<_> = stations
        .map(|(x, w, y)| {
            [
                [x, y, -w],
                [x, 0.15, -w * 0.93],
                [x, -0.8, -w * 0.6],
                [x, -1., 0.],
                [x, -0.8, w * 0.6],
                [x, 0.15, w * 0.93],
                [x, y, w],
            ]
        })
        .to_vec();
    for pair in rings.windows(2) {
        for i in 0..7 {
            let j = (i + 1) % 7;
            let (a, b, c, d) = (pair[0][i], pair[0][j], pair[1][j], pair[1][i]);
            points.extend([a, c, b, a, d, c]);
        }
    }
    for i in 1..6 {
        points.extend([rings[0][0], rings[0][i + 1], rings[0][i]]);
    }
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_computed_flat_normals()
}
pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |r, g, b, glow| {
        mats.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            emissive: LinearRgba::rgb(r * glow, g * glow, b * glow),
            cull_mode: None,
            double_sided: true,
            perceptual_roughness: 0.45,
            ..default()
        })
    };
    let red = paint(0.61, 0.115, 0.045, 0.);
    let white = paint(0.90, 0.85, 0.71, 0.);
    let dark = paint(0.04, 0.09, 0.115, 0.);
    let glass = paint(0.98, 0.59, 0.21, 2.);
    let lamp = paint(1., 0.7, 0.29, 12.);
    let cube = meshes.add(Cuboid::default());
    let fender = meshes.add(Torus::new(0.20, 0.33));
    commands
        .spawn((Launch, Transform::default(), Visibility::Hidden))
        .with_children(|root| {
            root.spawn((Mesh3d(meshes.add(hull())), MeshMaterial3d(red.clone())));
            let mut part = |x, y, z, w, h, d, m: &Handle<StandardMaterial>| {
                root.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(m.clone()),
                    Transform::from_xyz(x, y, z).with_scale(Vec3::new(w, h, d)),
                ));
            };
            part(-0.6, 1.42, 0., 7.8, 0.95, 3.12, &white);
            part(-0.6, 2.27, 0., 7.66, 0.83, 3.02, &dark);
            part(-0.6, 2.75, 0., 8.4, 0.18, 3.56, &white);
            part(1.6, 3.14, 0., 2.1, 0.74, 2.53, &white);
            part(1.6, 3.62, 0., 2.09, 0.6, 2.52, &dark);
            part(1.6, 3.98, 0., 2.45, 0.16, 2.92, &white);
            part(-1., 3.56, 0., 0.86, 1.64, 0.85, &red);
            part(-1., 4.36, 0., 0.9, 0.3, 0.9, &dark);
            part(0.76, 4.94, 0., 0.08, 2.1, 0.08, &white);
            part(0.76, 5.55, 0., 0.08, 0.09, 1.6, &white);
            part(0.76, 6., 0., 0.17, 0.2, 0.17, &lamp);
            for side in [-1., 1.] {
                for i in 0..9 {
                    part(
                        -3.98 + i as f32 * 0.84,
                        2.28,
                        side * 1.52,
                        0.64,
                        0.55,
                        0.04,
                        &glass,
                    );
                }
                for i in 0..3 {
                    part(
                        0.96 + i as f32 * 0.64,
                        3.62,
                        side * 1.27,
                        0.52,
                        0.46,
                        0.04,
                        &glass,
                    );
                }
                part(-0.5, 1.05, side * 1.82, 8., 0.1, 0.12, &dark);
                part(-0.5, 2.99, side * 1.6, 7.9, 0.046, 0.046, &white);
                for i in 0..10 {
                    part(
                        -4.4 + i as f32 * 0.86,
                        2.9,
                        side * 1.6,
                        0.037,
                        0.29,
                        0.037,
                        &white,
                    );
                }
            }
            for side in [-1., 1.] {
                for x in [-3., -0.3, 2.4] {
                    root.spawn((
                        Mesh3d(fender.clone()),
                        MeshMaterial3d(dark.clone()),
                        Transform::from_xyz(x, 0.72, side * 1.93)
                            .with_rotation(Quat::from_rotation_x(1.57)),
                    ));
                }
            }
        });
}
pub fn sail(
    signal: Res<Signal>,
    time: Res<Time>,
    mut vessel: Single<(&mut Transform, &mut Visibility), With<Launch>>,
) {
    let t = time.elapsed_secs();
    let (pose, vis) = &mut *vessel;
    **vis = if signal.stage >= 4 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let target = if signal.stage >= 6 { 405. } else { 451. };
    let z = if pose.translation.z == 0. {
        target
    } else {
        pose.translation.z
            + (target - pose.translation.z) * (1. - (-time.delta_secs() * 0.125).exp())
    };
    pose.translation = Vec3::new(-78. + 12. * (t * 0.07).sin(), 0.12 * (t * 1.3).sin(), z);
    pose.rotation = Quat::from_euler(
        EulerRot::YXZ,
        0.18,
        0.029 * (t * 1.12).sin(),
        0.016 * (t * 0.83).sin(),
    );
}
