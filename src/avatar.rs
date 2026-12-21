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
