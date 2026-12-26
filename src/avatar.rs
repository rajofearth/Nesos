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
    mut patch: Local<ripples::Patch>,
    mut grass_trail: Local<[Vec4; 4]>,
    mut grass_stride: Local<f32>,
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
        *grass_trail = [Vec4::ZERO; 4];
        *grass_stride = 0.;
        *brush = Vec2::ZERO;
    }
    let direction = step.normalize_or_zero();
    *brush = brush.lerp(direction * (speed * 0.6).min(1.), 1. - (-dt * 6.).exp());
    for mark in trail.iter_mut() {
        mark.z += dt;
    }
    for mark in grass_trail.iter_mut() {
        mark.z = (mark.z - dt * 0.55).max(0.);
    }
    *grass_stride += step.length();
    if *grass_stride > 0.42 && step.length() < 2. && speed > 0.1 {
        *grass_stride = 0.;
        grass_trail.rotate_right(1);
        grass_trail[0] = Vec4::new(p.x, p.z, 1., direction.y.atan2(direction.x));
    }
    let mut impact = None;
    *stride += step.length();
    if *stride > 0.56 && step.length() < 2. && speed > 0.1 {
        *stride = 0.;
        *foot = if *foot > 0. { -1. } else { 1. };
        let at = p.xz() + direction.perp() * 0.135 * *foot;
        if world::height(at.x, at.y) < 0. {
            impact = Some(at);
            trail.rotate_right(1);
            trail[0] = Vec4::new(at.x, at.y, 0., direction.y.atan2(direction.x));
        }
    }
    for (_, w) in water.iter_mut() {
        patch.advance(p.xz(), impact, dt, &mut w.ripples);
        w.wake = *trail;
        // Keep a 48 m depth grid aligned to the world even as the player moves.
        let base = (p.xz() / 1.5).floor() - Vec2::splat(16.);
        if w.bed[256].xy() != base || w.bed[256].z == 0. {
            w.bed[256] = base.extend(1.).extend(0.);
            for i in 0..1024 {
                let q = (base + Vec2::new((i % 32) as f32, (i / 32) as f32)) * 1.5;
                w.bed[i / 4][i % 4] = -world::height(q.x, q.y);
            }
        }
    }
    for (_, m) in grass.iter_mut() {
        m.extension.contact = Vec4::new(p.x, p.z, brush.x, brush.y);
        m.extension.trail = *grass_trail;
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
#[derive(Component)]
pub struct Gear(usize);
pub fn equipment(mut c: Commands, assets: Res<AssetServer>) {
    for (i, path) in [
        "grip05.glb#Scene0",
        "grip04.glb#Scene0",
        "grip07.glb#Scene0",
        "torch.glb#Scene0",
    ]
    .into_iter()
    .enumerate()
    {
        c.spawn((Gear(i), SceneRoot(assets.load(path)), Visibility::Hidden));
    }
}
// Softly blend the animated arm into a relaxed handheld torch grip after clip evaluation.
// Aims within anatomical yaw/pitch limits relative to the hiker's facing so orbiting the
// camera never twists the wrist through the torso, and eases back when toggled off.
pub fn grip(
    lamp: Single<(Entity, &SpotLight), With<Lamp>>,
    body: Res<Body>,
    parents: Query<&ChildOf>,
    hikers: Query<&Hiker>,
    names: Query<(Entity, &Name)>,
    pieces: Query<(Entity, &Gear)>,
    mut transforms: Query<&mut Transform>,
    camera: Single<Entity, With<Player>>,
    trunks: Res<Trunks>,
    mut water: ResMut<Assets<Water>>,
    time: Res<Time>,
    mut weight: Local<f32>,
    mut aim_dir: Local<Vec3>,
) {
    let want = if lamp.1.intensity > 0. && body.third && body.arm > 1.45 {
        1.
    } else {
        0.
    };
    let dt = time.delta_secs().min(0.1);
    *weight += (want - *weight) * (1. - (-dt * 12.).exp());
    let w = (*weight).clamp(0., 1.);
    if w < 0.004 {
        *weight = 0.;
        return;
    }
    let cam = *transforms.get(*camera).unwrap();
    // Hiker GLBs face local +Z (main.rs:519 adds PI to camera yaw for third-person).
    let body_fwd = Quat::from_rotation_y(body.facing) * Vec3::Z;
    let body_yaw = body_fwd.x.atan2(body_fwd.z);
    let cam_fwd = *cam.forward();
    let cam_yaw = cam_fwd.x.atan2(cam_fwd.z);
    let mut rel_yaw = (cam_yaw - body_yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    rel_yaw = rel_yaw.clamp(-0.92, 0.92);
    let pitch = cam_fwd.y.asin().clamp(-0.66, 0.66);
    let clamped_yaw = body_yaw + rel_yaw;
    let desired_dir = Vec3::new(
        clamped_yaw.sin() * pitch.cos(),
        pitch.sin(),
        clamped_yaw.cos() * pitch.cos(),
    )
    .normalize_or_zero();
    if aim_dir.length_squared() < 0.1 {
        *aim_dir = desired_dir;
    } else {
        *aim_dir = aim_dir
            .lerp(desired_dir, 1. - (-dt * 14.).exp())
            .normalize_or_zero();
    }
    let mut wrist = None;
    let mut upper = None;
    let mut forearm = None;
    for (e, name) in &names {
        if !parents
            .iter_ancestors(e)
            .any(|a| hikers.get(a).is_ok_and(|h| h.0 == body.choice))
        {
            continue;
        }
        match name.as_str() {
            "Bip01 R Hand" => wrist = Some(e),
            "Bip01 R UpperArm" => upper = Some(e),
            "Bip01 R Forearm" => forearm = Some(e),
            _ => {}
        }
        if let Some(id) = name.as_str().strip_prefix("Bip01 R Finger") {
            let joint = id
                .as_bytes()
                .get(1)
                .map_or(0, |n| (n - b'0') as usize)
                .min(2);
            let angles = if id.starts_with('0') {
                [0.65, 0.52, 0.67]
            } else {
                [1.05, 1.34, 0.84]
            };
            if let Ok(mut tr) = transforms.get_mut(e) {
                tr.rotation = tr.rotation.slerp(Quat::from_rotation_z(angles[joint]), w);
            }
        }
    }
    // Relaxed shoulder carry with gentle yaw twist and pitch lift blended onto the walk cycle.
    if let Some(e) = upper {
        if let Ok(mut tr) = transforms.get_mut(e) {
            let hold =
                Quat::from_rotation_y(rel_yaw * 0.28) * Quat::from_rotation_z(-0.78 - pitch * 0.30);
            tr.rotation = tr.rotation.slerp(tr.rotation * hold, w);
        }
    }
    if let Some(e) = forearm {
        if let Ok(mut tr) = transforms.get_mut(e) {
            let bend = Quat::from_rotation_z(-0.72 - pitch * 0.22);
            tr.rotation = tr.rotation.slerp(tr.rotation * bend, w);
        }
    }
    let Some(wrist) = wrist else { return };
    let mut parent = GlobalTransform::IDENTITY;
    let chain = parents.iter_ancestors(wrist).collect::<Vec<_>>();
    for &e in chain.iter().rev() {
        if let Ok(t) = transforms.get(e) {
            parent = parent.mul_transform(*t);
        }
    }
    let mut hand = transforms.get_mut(wrist).unwrap();
    let joint = parent.transform_point(hand.translation);
    // Aim softly from the hand toward a comfortable target ahead along the clamped direction.
    let target_rot = Transform::from_translation(joint)
        .looking_to(*aim_dir, Vec3::Y)
        .rotation;
    // Local +X runs down the fingers, +Y curls across the palm, +Z follows the barrel.
    let basis = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Y, Vec3::NEG_X, Vec3::NEG_Z));
    let desired_hand = parent.rotation().inverse() * target_rot * basis;
    hand.rotation = hand.rotation.slerp(desired_hand, w);
    let origin = parent
        .mul_transform(*hand)
        .transform_point(Vec3::new(8.2, 3.45, 0.));
    let barrel_ray = target_rot * Vec3::NEG_Z;
    // Keep the beam anchored near the barrel, leaning softly toward the camera crosshair inside a cone.
    let beam_dir = barrel_ray.lerp(cam_fwd, 0.35).normalize_or_zero();
    let rotation = Transform::from_translation(origin)
        .looking_to(beam_dir, Vec3::Y)
        .rotation;
    let blocked = |p: Vec3| {
        trunks
            .0
            .iter()
            .any(|&(x, z)| (p.x - x).powi(2) + (p.z - z).powi(2) < 0.50 * 0.50)
    };
    let mut lens = origin + beam_dir * 0.11;
    // Keep the prop attached. Retract only the emitter if the lens enters bark.
    if blocked(lens) {
        lens = joint;
        for step in (1..=8).rev() {
            let candidate = joint.lerp(origin + beam_dir * 0.11, step as f32 / 8.);
            if !blocked(candidate) {
                lens = candidate;
                break;
            }
        }
    }
    if want > 0. {
        for (e, g) in &pieces {
            if g.0 == 3 {
                let mut tr = transforms.get_mut(e).unwrap();
                tr.translation = origin;
                tr.rotation = rotation * Quat::from_rotation_y(std::f32::consts::PI);
            }
        }
        let mut light = transforms.get_mut(lamp.0).unwrap();
        light.translation = lens;
        light.rotation = rotation;
        for (_, w) in water.iter_mut() {
            w.beam = light.translation.extend(1.);
            w.ray = beam_dir.extend(0.);
        }
    }
}
pub fn flashlight(
    keys: Res<ButtonInput<KeyCode>>,
    menu: Res<menu::Menu>,
    body: Res<Body>,
    cam: Single<&Transform, With<Player>>,
    sun: Single<(&DirectionalLight, &Transform), (Without<Lamp>, Without<Gear>)>,
    mut lamp: Single<(&mut SpotLight, &mut Transform), (With<Lamp>, Without<Player>)>,
    mut hint: Single<&mut Visibility, With<Hint>>,

    trunks: Res<Trunks>,
    props: Query<
        (&Transform, &Prop),
        (Without<Gear>, Without<Lamp>, Without<Player>, Without<Hint>),
    >,
    mut gear: Query<
        (&Gear, &mut Transform, &mut Visibility),
        (Without<Lamp>, Without<Player>, Without<Hint>),
    >,
    mut water: ResMut<Assets<Water>>,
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
    lamp.0.intensity = if *on {
        if dark { 5600000. } else { 2000000. }
    } else {
        0.
    };
    let third = body.third && body.arm > 1.45 && body.pos.is_some();
    let clear = |p: Vec3| {
        if trunks
            .0
            .iter()
            .any(|&(x, z)| (p.x - x).powi(2) + (p.z - z).powi(2) < 0.42 * 0.42)
        {
            return false;
        }
        props.iter().all(|(tr, prop)| {
            prop.fern
                || tr.scale.x <= 0.48
                || tr.translation.xz().distance_squared(p.xz())
                    >= (0.26 + tr.scale.x * 0.38).powi(2)
        })
    };
    let offset = *cam.right() * 0.17 - *cam.up() * 0.14 + *cam.forward() * 0.50;
    let ray = *cam.forward();
    let mut origin = cam.translation + offset;
    if *on && !third && (!clear(origin) || !clear(origin + ray * 0.11)) {
        origin = cam.translation - *cam.up() * 0.08;
        for step in (1..=20).rev() {
            let o = cam.translation + offset * (step as f32 / 20.);
            if clear(o) && clear(o + ray * 0.11) {
                origin = o;
                break;
            }
        }
    }
    let aim = cam.translation + *cam.forward() * 12.;
    let mut pose = Transform::from_translation(origin).looking_at(aim, *cam.up());
    pose.rotate_local_z(-0.18);
    for (piece, mut tr, mut vis) in &mut gear {
        *tr = pose;
        if piece.0 == 3 {
            tr.rotate_local_y(std::f32::consts::PI);
            tr.scale = Vec3::splat(1.05);
        } else {
            tr.scale = Vec3::splat(0.95);
        }
        *vis = if *on && (piece.0 == 3 || (!third && piece.0 == body.choice)) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    *lamp.1 = pose;
    lamp.1.translation += *pose.forward() * 0.11;
    lamp.0.shadows_enabled = *on;
    for (_, w) in water.iter_mut() {
        w.beam = lamp.1.translation.extend(if *on { 1. } else { 0. });
        w.ray = pose.forward().as_vec3().extend(0.);
    }
}
