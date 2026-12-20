use super::*;
#[derive(Resource, Default)]
pub struct Body {
    pub pos: Option<Vec3>,
    pub speed: f32,
}
#[derive(Component)]
pub struct Prop {
    pub fern: bool,
}
pub fn pose(
    body: Res<Body>,
    cam: Single<&Transform, (With<Player>, Without<Prop>)>,
    mut props: Query<(&mut Transform, &Prop), Without<Player>>,
    mut water: ResMut<Assets<Water>>,
    mut grass: ResMut<Assets<meadow::Grass>>,
    time: Res<Time>,
    session: Res<Session>,
    mut wake: Local<f32>,
) {
    let mut p = body.pos.unwrap_or(cam.translation);
    if body.pos.is_none() {
        p.y = world::height(p.x, p.z).max(-1.55);
    }

    let speed = if session.smoke && std::env::args().any(|a| a == "--roam") {
        3.
    } else {
        body.speed
    };
    for (mut tr, prop) in &mut props {
        if prop.fern {
            let d = tr.translation - p;
            let a = Vec3::Y.cross(d).normalize_or_zero();
            let tilt = (1. - d.xz().length()).clamp(0., 1.);
            let target = if a == Vec3::ZERO {
                Quat::IDENTITY
            } else {
                Quat::from_axis_angle(a, tilt)
            };
            tr.rotation = tr
                .rotation
                .slerp(target, 1. - (-12. * time.delta_secs()).exp());
        }
    }
    *wake =
        (*wake - time.delta_secs() * 1.7).max(if p.y < 0. { (speed * 0.5).min(1.) } else { 0. });
    for (_, w) in water.iter_mut() {
        w.wake = Vec4::new(p.x, p.z, *wake, 0.);
    }
    for (_, m) in grass.iter_mut() {
        m.extension.contact = p.xz();
    }
}
