use super::*;
#[derive(Resource, Default)]
pub struct Body {
    pub pos: Option<Vec3>,
    pub speed: f32,
    pub third: bool,
    pub choice: usize,
    pub arm: f32,
    pub facing: f32,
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
    mut last: Local<Option<Vec2>>,
    mut trail: Local<[Vec4; 4]>,
    mut stride: Local<f32>,
    mut foot: Local<f32>,
    mut brush: Local<Vec2>,
    menu: Res<menu::Menu>,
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
    if menu.stopped() {
        return;
    }
    let dt = time.delta_secs();
    if last.is_none() {
        for mark in trail.iter_mut() {
            mark.z = 10.;
        }
    }
    let step = p.xz() - last.replace(p.xz()).unwrap_or(p.xz());
    if step.length() > 2. {
        *trail = [Vec4::splat(10.); 4];
        *brush = Vec2::ZERO;
    }
    let direction = step.normalize_or_zero();
    *brush = brush.lerp(direction * (speed * 0.6).min(1.), 1. - (-dt * 6.).exp());
    for mark in trail.iter_mut() {
        mark.z += dt;
    }
    *stride += step.length();
    if *stride > 0.56 && step.length() < 2. && speed > 0.1 {
        *stride = 0.;
        *foot = if *foot > 0. { -1. } else { 1. };
        let at = p.xz() + direction.perp() * 0.135 * *foot;
        if world::height(at.x, at.y) < 0. {
            trail.rotate_right(1);
            trail[0] = Vec4::new(at.x, at.y, 0., direction.y.atan2(direction.x));
        }
    }
    for (_, w) in water.iter_mut() {
        w.wake = *trail;
    }
    for (_, m) in grass.iter_mut() {
        m.extension.contact = Vec4::new(p.x, p.z, brush.x, brush.y);
    }
}
#[derive(Component)]
pub struct Hiker(usize);
#[derive(Resource)]
pub struct Motions(Vec<(Handle<AnimationGraph>, Vec<AnimationNodeIndex>)>);
pub fn spawn(
    mut c: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut body: ResMut<Body>,
) {
    let mut clips = vec![];
    body.third = std::env::args().any(|a| a == "--hiker");
    body.facing = 2.48;
    body.arm = 4.1;
    for (i, path) in [
        "Male_Adult_05.glb",
        "Female_Adult_04.glb",
        "Female_Adult_07.glb",
    ]
    .into_iter()
    .enumerate()
    {
        let (g, n) = AnimationGraph::from_clips(
            [0, 1, 2].map(|k| assets.load(GltfAssetLabel::Animation(k).from_asset(path))),
        );
        clips.push((graphs.add(g), n));
        c.spawn((
            Hiker(i),
            SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(path))),
            Visibility::Hidden,
        ));
    }
    c.insert_resource(Motions(clips));
}
pub fn animate(
    mut c: Commands,
    body: Res<Body>,
    clips: Res<Motions>,
    mut players: Query<(
        Entity,
        &mut AnimationPlayer,
        Option<&mut AnimationTransitions>,
    )>,
    parents: Query<&ChildOf>,
    mut models: Query<(&Hiker, &mut Transform, &mut Visibility), Without<Player>>,
    cam: Single<&Transform, With<Player>>,
    session: Res<Session>,
) {
    let preview = session.smoke && std::env::args().any(|a| a == "--lineup");
    for (e, mut player, trans) in &mut players {
        let Some(index) = parents
            .iter_ancestors(e)
            .find_map(|a| models.get(a).ok().map(|m| m.0.0))
        else {
            continue;
        };
        let (g, n) = &clips.0[index];
        let k = if preview && std::env::args().any(|a| a == "--stride") {
            1
        } else if body.speed < 0.1 {
            0
        } else if body.speed > 2.7 {
            2
        } else {
            1
        };
        let clip = n[k];
        if let Some(mut t) = trans {
            if !preview && k > 0 {
                if let Some(active) = player.animation_mut(clip) {
                    active.set_speed(
                        (body.speed / if k == 1 { 1.48 } else { 4.15 }).clamp(0.62, 1.35),
                    );
                }
            }
            if t.get_main_animation() != Some(clip) {
                t.play(&mut player, clip, std::time::Duration::from_millis(180))
                    .repeat();
            }
        } else {
            let mut t = AnimationTransitions::new();
            t.play(&mut player, clip, std::time::Duration::ZERO)
                .repeat();
            c.entity(e).insert((AnimationGraphHandle(g.clone()), t));
        }
    }
    let Some(p) = body.pos else {
        for (_, _, mut v) in &mut models {
            *v = Visibility::Hidden;
        }
        return;
    };
    for (h, mut tr, mut v) in &mut models {
        *v = if preview || (body.third && h.0 == body.choice && body.arm > 1.45) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        tr.translation = p;
        tr.rotation = Quat::from_rotation_y(body.facing);
        if preview {
            tr.translation += *cam.right() * (h.0 as f32 - 1.) * 1.35;
            tr.translation.y = world::height(tr.translation.x, tr.translation.z);
            tr.rotation = Quat::from_rotation_y(
                -0.66
                    + if std::env::args().any(|a| a == "--stride") {
                        1.57
                    } else {
                        0.
                    },
            );
        }
    }
}

#[derive(Component)]
pub struct Lamp;
#[derive(Component)]
pub struct Hint;
pub fn flashlight(
    keys: Res<ButtonInput<KeyCode>>,
    menu: Res<menu::Menu>,
    body: Res<Body>,
    cam: Single<&Transform, With<Player>>,
    sun: Single<(&DirectionalLight, &Transform), Without<Lamp>>,
    mut lamp: Single<(&mut SpotLight, &mut Transform), (With<Lamp>, Without<Player>)>,
    mut hint: Single<&mut Visibility, With<Hint>>,
    mut on: Local<bool>,
    mut dusk: Local<bool>,
    mut remaining: Local<f32>,
    time: Res<Time>,
) {
    let dark = sun.0.illuminance < 3400. || sun.1.translation.y < 0.56;
    if dark && !*dusk {
        *remaining = 7.;
    }
    *dusk = dark;
    if !menu.stopped() {
        let test = time.elapsed_secs() >= 8.
            && !*on
            && std::env::args().any(|a| a == "--test-lamp")
            && std::env::args().any(|a| a == "--smoke");
        if keys.just_pressed(KeyCode::KeyF) || test {
            *on = !*on;
            *remaining = 0.;
        }
        *remaining -= time.delta_secs();
    }
    **hint = if dark && *remaining > 0. && !menu.stopped() {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    lamp.0.intensity = if *on { 1850000. } else { 0. };
    let aim = cam.translation + *cam.forward() * 11. - Vec3::Y * 0.6;
    let origin = if body.third && body.arm > 1.45 {
        body.pos
            .map(|p| p + Vec3::Y * 1.47)
            .unwrap_or(cam.translation)
    } else {
        cam.translation
    };
    *lamp.1 = Transform::from_translation(origin + *cam.right() * 0.23 + *cam.forward() * 0.32)
        .looking_at(aim, Vec3::Y);
}
