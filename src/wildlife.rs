use crate::{Player, avatar::Body, menu::Menu, world};
use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};

#[derive(Component)]
pub struct Minnow {
    home: Vec2,
    phase: f32,
    velocity: Vec2,
    yaw: f32,
    speed: f32,
}
#[derive(Component)]
pub struct Firefly(Vec3, f32);

pub fn spawn(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let sphere = meshes.add(Sphere::new(1.).mesh().uv(10, 6));
    // Natural dark olive-bronze creek minnow back and translucent dark fins so they
    // read organically beneath clear water rather than glowing pale ovals.
    let scales = mats.add(StandardMaterial {
        base_color: Color::srgb(0.14, 0.17, 0.13),
        metallic: 0.22,
        perceptual_roughness: 0.34,
        ..default()
    });
    let belly = mats.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.35, 0.31),
        metallic: 0.18,
        perceptual_roughness: 0.40,
        ..default()
    });
    let fin = mats.add(Color::srgb(0.10, 0.12, 0.08));
    let glow = mats.add(StandardMaterial {
        emissive: LinearRgba::rgb(7., 9., 1.2),
        unlit: true,
        ..default()
    });
    // Distribute several small creek schools along deeper pools and the western lake.
    let schools = [
        (Vec2::new(world::river(-8.), -8.), 5),
        (Vec2::new(world::river(2.), 2.), 6),
        (Vec2::new(world::river(13.), 13.), 5),
        (Vec2::new(world::river(26.), 26.), 5),
        (Vec2::new(-128., 15.), 7),
        (Vec2::new(-98., -2.), 7),
    ];
    for (school, (home, count)) in schools.into_iter().enumerate() {
        for i in 0..count {
            let phase = (i as f32 * 2.39996) + (school as f32 * 1.7);
            let p = home + Vec2::from_angle(phase) * (0.28 + 0.14 * (i % 3) as f32);
            let bed = world::height(p.x, p.y);
            if bed > -0.26 {
                continue;
            }
            // Realistic fingerling / creek minnow length (~8-13 cm total).
            let scale = 0.68 + 0.34 * (0.5 + 0.5 * (phase * 1.37).cos());
            let dir = Vec2::from_angle(phase);
            let yaw = (-dir.x).atan2(-dir.y);
            c.spawn((
                Name::new("Minnow"),
                Minnow {
                    home,
                    phase,
                    velocity: dir * 0.22,
                    yaw,
                    speed: 0.24 + 0.14 * (0.5 + 0.5 * phase.sin()),
                },
                Transform::from_xyz(p.x, (bed + 0.14).min(-0.14), p.y)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::splat(scale)),
                Visibility::default(),
            ))
            .with_children(|b| {
                for (mat, pos, size) in [
                    (&scales, Vec3::new(0., 0.002, 0.), Vec3::new(0.011, 0.015, 0.056)),
                    (&belly, Vec3::new(0., -0.004, -0.004), Vec3::new(0.009, 0.010, 0.044)),
                    (&fin, Vec3::new(0., 0., 0.058), Vec3::new(0.003, 0.018, 0.018)),
                    (&fin, Vec3::new(0., 0.013, 0.008), Vec3::new(0.002, 0.009, 0.015)),
                ] {
                    b.spawn((
                        Mesh3d(sphere.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform::from_translation(pos).with_scale(size),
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

fn wrap_angle(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

pub fn update(
    time: Res<Time>,
    menu: Res<Menu>,
    body: Res<Body>,
    sun: Single<&DirectionalLight>,
    player: Single<&Transform, With<Player>>,
    obstacles: Query<
        (&Transform, &crate::avatar::Prop),
        (Without<Player>, Without<Minnow>, Without<Firefly>),
    >,
    mut clock: Local<f32>,
    mut fish: Query<(&mut Minnow, &mut Transform), (Without<Player>, Without<crate::avatar::Prop>)>,
    mut lights: Query<
        (&Firefly, &mut Transform, &mut Visibility),
        (Without<Minnow>, Without<Player>, Without<crate::avatar::Prop>),
    >,
) {
    if menu.stopped() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    *clock += dt;
    let t = *clock;
    let eye = body.pos.unwrap_or(player.translation).xz();

    // Cache nearby submerged/bank boulders once per frame so fish glide around them.
    let rocks: Vec<(Vec2, f32)> = obstacles
        .iter()
        .filter_map(|(tr, prop)| {
            if prop.fern {
                return None;
            }
            let pos = tr.translation.xz();
            if eye.distance_squared(pos) > 1024. || tr.translation.y > 0.35 {
                return None;
            }
            Some((pos, tr.scale.x.max(tr.scale.z) * 0.58 + 0.24))
        })
        .collect();

    for (mut f, mut tr) in &mut fish {
        let p = tr.translation.xz();
        if eye.distance_squared(p) > 900. {
            continue;
        }
        let away = p - eye;
        let alarm = (1. - away.length() / 2.6).clamp(0., 1.);
        // Gentle wandering target inside the school's pool.
        let goal = f.home
            + Vec2::new((t * 0.34 + f.phase * 0.3).sin(), (t * 0.26).cos()) * 0.72
            + Vec2::from_angle(f.phase + t * 0.24) * 0.42;
        let mut steer = (goal - p).clamp_length_max(f.speed)
            + away.normalize_or_zero() * alarm * 1.15;

        // Depth-gradient steering: smoothly turn back toward deeper water before hitting a bank.
        let probe = 0.42;
        let hx = world::height(p.x + probe, p.y) - world::height(p.x - probe, p.y);
        let hz = world::height(p.x, p.y + probe) - world::height(p.x, p.y - probe);
        let bed_now = world::height(p.x, p.y);
        if bed_now > -0.34 {
            let deeper = Vec2::new(-hx, -hz).normalize_or_zero();
            let urgency = ((bed_now + 0.34) / 0.16).clamp(0., 1.);
            steer += deeper * (0.45 + 1.25 * urgency);
        }

        // Smooth tangential repulsion around submerged cobbles/boulders so fish never jam or spin.
        for &(rp, rad) in &rocks {
            let d = p - rp;
            let dist2 = d.length_squared();
            let avoid = rad + 0.35;
            if dist2 < avoid * avoid && dist2 > 1e-5 {
                let dist = dist2.sqrt();
                let n = d / dist;
                let tang = Vec2::new(-n.y, n.x) * if f.phase.sin() >= 0. { 1. } else { -1. };
                let w = ((avoid - dist) / avoid).clamp(0., 1.);
                steer += (n * 0.75 + tang * 0.65) * (0.55 + 1.4 * w);
            }
        }

        // Clamp turn rate and speed so headings remain fluid and fish never jitter-twist.
        let target_speed = (f.speed + alarm * 0.75).min(1.1);
        let desired_dir = steer.normalize_or_zero();
        if desired_dir.length_squared() > 0.01 {
            let desired_yaw = (-desired_dir.x).atan2(-desired_dir.y);
            let diff = wrap_angle(desired_yaw - f.yaw);
            let max_turn = (2.8 + alarm * 3.5) * dt;
            f.yaw = wrap_angle(f.yaw + diff.clamp(-max_turn, max_turn));
        }
        let fwd = Vec2::new(-f.yaw.sin(), -f.yaw.cos());
        f.velocity = f.velocity.lerp(fwd * target_speed, 1. - (-dt * 4.5).exp());
        let mut q = p + f.velocity * dt;

        // Hard safety keep-out from dry banks or solid boulder cores without flipping yaw.
        for &(rp, rad) in &rocks {
            let d = q - rp;
            let dist = d.length();
            if dist < rad && dist > 1e-4 {
                q = rp + (d / dist) * rad;
            }
        }
        let bed = world::height(q.x, q.y);
        if bed > -0.18 {
            let deeper = Vec2::new(-hx, -hz).normalize_or_zero();
            q = p + deeper * (target_speed * dt * 0.65);
        }
        let final_bed = world::height(q.x, q.y);
        let swim_y = (-0.15 - 0.12 * alarm + 0.018 * (t * 1.4 + f.phase).sin())
            .max(final_bed + 0.055)
            .min(-0.08);
        tr.translation = Vec3::new(q.x, swim_y, q.y);
        let wag = 0.085 * (t * (10. + alarm * 6.) + f.phase).sin();
        tr.rotation = Quat::from_rotation_y(f.yaw + wag);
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
