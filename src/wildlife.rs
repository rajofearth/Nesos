use crate::{Player, avatar::Body, menu::Menu, world};
use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};

#[derive(Component)]
pub struct Minnow {
    home: Vec2,
    phase: f32,
    velocity: Vec2,
}
#[derive(Component)]
pub struct Firefly(Vec3, f32);

pub fn spawn(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let sphere = meshes.add(Sphere::new(1.).mesh().uv(10, 6));
    let scales = mats.add(StandardMaterial {
        base_color: Color::srgb(0.27, 0.38, 0.32),
        metallic: 0.33,
        perceptual_roughness: 0.36,
        ..default()
    });
    let fin = mats.add(Color::srgb(0.19, 0.21, 0.12));
    let glow = mats.add(StandardMaterial {
        emissive: LinearRgba::rgb(7., 9., 1.2),
        unlit: true,
        ..default()
    });
    for (school, home) in [
        Vec2::ZERO,
        Vec2::new(world::river(14.), 14.),
        Vec2::new(-131., 14.),
        Vec2::new(-95., -4.),
    ]
    .into_iter()
    .enumerate()
    {
        for i in 0..6 {
            let phase = (i + school * 6) as f32 * 2.4;
            let p = home + Vec2::from_angle(phase) * 0.42;
            if world::height(p.x, p.y) > -0.24 {
                continue;
            }
            c.spawn((
                Name::new("Minnow"),
                Minnow {
                    home,
                    phase,
                    velocity: Vec2::ZERO,
                },
                Transform::from_xyz(p.x, -0.15, p.y)
                    .with_scale(Vec3::splat(0.85 + 0.18 * phase.cos())),
                Visibility::default(),
            ))
            .with_children(|b| {
                for (mat, z, size) in [
                    (&scales, 0., Vec3::new(0.026, 0.037, 0.125)),
                    (&fin, 0.125, Vec3::new(0.008, 0.043, 0.035)),
                ] {
                    b.spawn((
                        Mesh3d(sphere.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform::from_xyz(0., 0., z).with_scale(size),
                        NotShadowCaster,
                        RenderLayers::layer(1),
                    ));
                }
            });
        }
    }
    for i in 0..40 {
        let phase = i as f32 * 2.39996;
        let x = if i < 20 {
            -5.5 + 2. * phase.sin()
        } else {
            -141. + phase.sin() * 2.
        };
        let z = 12. + phase.cos() * 7.;
        let home = Vec3::new(x, world::height(x, z).max(0.) + 0.78, z);
        c.spawn((
            Name::new("Firefly"),
            Firefly(home, phase),
            Mesh3d(sphere.clone()),
            MeshMaterial3d(glow.clone()),
            Transform::from_translation(home),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

pub fn update(
    time: Res<Time>,
    menu: Res<Menu>,
    body: Res<Body>,
    sun: Single<&DirectionalLight>,
    player: Single<&Transform, With<Player>>,
    mut clock: Local<f32>,
    mut fish: Query<(&mut Minnow, &mut Transform), Without<Player>>,
    mut lights: Query<
        (&Firefly, &mut Transform, &mut Visibility),
        (Without<Minnow>, Without<Player>),
    >,
) {
    if menu.stopped() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    *clock += dt;
    let t = *clock;
    let eye = body.pos.unwrap_or(player.translation).xz();
    for (mut f, mut tr) in &mut fish {
        let p = tr.translation.xz();
        if eye.distance_squared(p) > 900. {
            continue;
        }
        let away = p - eye;
        let alarm = (1. - away.length() / 2.8).clamp(0., 1.);
        let goal = f.home
            + Vec2::new((t * 0.46).sin(), (t * 0.32).cos()) * 0.85
            + Vec2::from_angle(f.phase + t * 0.31) * 0.51;
        let want = (goal - p).clamp_length_max(0.44) + away.normalize_or_zero() * alarm * 2.3;
        f.velocity = f.velocity.lerp(want, 1. - (-dt * 5.).exp());
        let q = p + f.velocity * dt;
        let bed = world::height(q.x, q.y);
        if bed > -0.22 {
            f.velocity = (f.home - p).normalize_or_zero() * 0.5;
            continue;
        }
        tr.translation = Vec3::new(
            q.x,
            (-0.16 - 0.16 * alarm + 0.025 * (t + f.phase).sin()).max(bed + 0.065),
            q.y,
        );
        if f.velocity.length_squared() > 0.0001 {
            tr.rotation = Quat::from_rotation_y(
                (-f.velocity.x).atan2(-f.velocity.y) + 0.12 * (t * 15. + f.phase).sin(),
            );
        }
    }
    for (Firefly(home, phase), mut tr, mut vis) in &mut lights {
        let blink = (0.5 + 0.5 * (t * 2.7 + phase).sin()).powi(4);
        if sun.illuminance > 1250. || blink < 0.035 || eye.distance_squared(home.xz()) > 625. {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        tr.translation = *home
            + Vec3::new(
                (t * 0.65 + phase).sin(),
                0.31 * (t * 1.6 + phase).cos(),
                (t * 0.79 + phase).cos(),
            );
        tr.scale = Vec3::splat(0.014 * blink.sqrt());
    }
}
