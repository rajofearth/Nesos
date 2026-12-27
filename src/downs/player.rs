//! Rocketbox locomotion, shoulder camera and post-animation secondary motion.
use super::{
    DownsCamera, SceneState, terrain_height,
    weather::WeatherState,
    wind::{WIND_GRID, WIND_SPAN, WindField},
    woods::Woods,
};
use bevy::{
    app::AnimationSystems,
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    transform::TransformSystems,
};
use std::f32::consts::PI;

pub(super) mod beam;
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        beam::install(app);
        let smoke = std::env::args().any(|a| a == "--smoke");
        let saved_third = if smoke {
            false
        } else {
            super::menu::SavedSettings::load_from_disk().third_person
        };
        app.add_plugins(MaterialPlugin::<Wool>::default())
            .insert_resource(View {
                third: std::env::args().any(|a| a == "--third") || saved_third,
                stride: smoke && std::env::args().any(|a| a == "--stride"),
                ..default()
            })
            .add_systems(PostStartup, spawn)
            .add_systems(Update, (locomotion, lighting).after(super::control))
            .add_systems(
                PostUpdate,
                (pose, simulate)
                    .chain()
                    .after(AnimationSystems)
                    .before(TransformSystems::Propagate),
            )
            .add_systems(Last, help);
    }
}

fn help(mut hud: Single<&mut Text, With<super::HudText>>) {
    if hud.is_changed() && hud.0.contains("VSync [V]") {
        hud.0 = hud
            .0
            .replace("VSync [V]", "View [V]   Torch [F]   VSync [F2]");
    }
}

#[derive(Resource, Default)]
pub struct View {
    pub third: bool,
    stride: bool,
    eye: Option<Transform>,
    base: Vec3,
    velocity: Vec3,
    input: Vec3,
    arm: f32,
    spring: f32,
    facing: Quat,
    torch: Torch,
}

impl View {
    pub fn begin(&mut self, keys: &ButtonInput<KeyCode>, cam: &mut Transform, tour: bool) {
        if let Some(eye) = self.eye {
            *cam = eye;
        }
        if tour {
            self.third = false;
            self.eye = None;
            self.arm = 0.;
            self.spring = 0.;
        } else if keys.just_pressed(KeyCode::KeyV) {
            self.third = !self.third;
            if self.third {
                self.facing = Quat::from_rotation_y(cam.rotation.to_euler(EulerRot::YXZ).0 + PI);
            }
        }
    }

    pub fn motion(&mut self, input: Vec3, speed: f32, dt: f32) -> Vec3 {
        if self.third {
            let pace = if speed > 6. { 4.6 } else { 1.65 };
            self.input = self.input.lerp(input * pace, 1. - (-13. * dt).exp());
            self.input
        } else {
            self.input = Vec3::ZERO;
            input * speed
        }
    }

    pub fn follow(&mut self, cam: &mut Transform, woods: &Woods, dt: f32, tour: bool) {
        if self.stride && self.third && !tour {
            let step = cam.forward().xz().normalize_or_zero() * 4.6 * dt;
            let next = woods.walk(cam.translation.xz(), step);
            cam.translation = Vec3::new(next.x, terrain_height(next) + 1.75, next.y);
        }
        let p = cam.translation.xz();
        let base = Vec3::new(p.x, terrain_height(p), p.y);
        let step = base - self.base;
        let reset = self.eye.is_none() || step.length() > 2.;
        let yaw = cam.rotation.to_euler(EulerRot::YXZ).0;
        if reset {
            self.facing = Quat::from_rotation_y(yaw + PI);
            self.velocity = Vec3::ZERO;
            self.arm = self.third as u8 as f32;
            self.spring = 0.;
        } else {
            self.velocity = self
                .velocity
                .lerp(step / dt.max(0.001), 1. - (-18. * dt).exp());
        }
        self.base = base;
        self.eye = (!tour).then_some(*cam);
        if self.velocity.xz().length() > 0.11 {
            let heading = self.velocity.x.atan2(self.velocity.z);
            self.facing = self
                .facing
                .slerp(Quat::from_rotation_y(heading), 1. - (-14. * dt).exp());
        }
        // Exact critically damped boom response, independent of render frame rate.
        let target = self.third as u8 as f32;
        let err = self.arm - target;
        let b = self.spring + 12. * err;
        let decay = (-12. * dt).exp();
        self.arm = target + (err + b * dt) * decay;
        self.spring = (self.spring - b * 12. * dt) * decay;
        if self.arm < 0.001 {
            return;
        }
        let pivot = base + Vec3::Y * 1.23;
        let end = pivot + *cam.back() * 2.84 + *cam.right() * 0.62;
        let mut boom = clear_boom(pivot, end);
        for (root, size, breadth) in woods.planting() {
            if root.xz().distance_squared(p) > 14. {
                continue;
            }
            let ray = (boom - pivot).xz();
            let t = ((root.xz() - p).dot(ray) / ray.length_squared().max(0.001)).clamp(0., 1.);
            if (p + ray * t).distance(root.xz()) < 0.24 + size * breadth * 0.09 {
                boom = pivot.lerp(boom, (t - 0.18).max(0.));
            }
        }
        cam.translation = cam.translation.lerp(boom, self.arm);
        cam.translation.y = cam
            .translation
            .y
            .max(terrain_height(cam.translation.xz()) + 0.28);
    }

    pub fn contact(&self, p: Vec2) -> Vec4 {
        let at = if self.arm > 0.001 { self.base.xz() } else { p };
        Vec4::new(at.x, at.y, self.velocity.x, self.velocity.z)
    }

    pub fn set_third_person(&mut self, third: bool, cam: &Transform) {
        if self.third != third {
            self.third = third;
            if third {
                self.facing = Quat::from_rotation_y(cam.rotation.to_euler(EulerRot::YXZ).0 + PI);
            }
        }
    }

    pub fn set_torch_mode(&mut self, mode: TorchMode) {
        self.torch.mode = mode;
        match mode {
            TorchMode::On => self.torch.on = true,
            TorchMode::Off => self.torch.on = false,
            TorchMode::Auto => self.torch.on = self.torch.dark,
        }
    }

    pub fn reset_after_teleport(&mut self, cam: &Transform) {
        self.eye = Some(*cam);
        self.velocity = Vec3::ZERO;
        let p = cam.translation.xz();
        self.base = Vec3::new(p.x, terrain_height(p), p.y);
        self.facing = Quat::from_rotation_y(cam.rotation.to_euler(EulerRot::YXZ).0 + PI);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TorchMode {
    #[default]
    Auto,
    On,
    Off,
}

fn clear_boom(origin: Vec3, end: Vec3) -> Vec3 {
    let mut last = origin;
    for i in 1..=16 {
        let at = origin.lerp(end, i as f32 / 16.);
        if at.y < terrain_height(at.xz()) + 0.28 {
            break;
        }
        last = at;
    }
    last
}

#[derive(Default)]
struct Torch {
    mode: TorchMode,
    dark: bool,
    on: bool,
    amount: f32,
}
impl Torch {
    fn update(&mut self, day: f32, toggle: bool, dt: f32) {
        let dark = day < if self.dark { 0.57 } else { 0.42 };
        if self.dark != dark {
            self.dark = dark;
            if self.mode == TorchMode::Auto {
                self.on = dark;
            }
        }
        if toggle {
            self.on = !self.on;
        } else if self.mode == TorchMode::On {
            self.on = true;
        } else if self.mode == TorchMode::Off {
            self.on = false;
        }
        self.amount += (self.on as u8 as f32 - self.amount) * (1. - (-11. * dt).exp());
    }
}

#[derive(Component)]
struct Hiker;
#[derive(Component)]
struct Sun;
#[derive(Component, PartialEq)]
enum Gear {
    Hand,
    Barrel,
    Spill,
    Cone,
}
#[derive(Resource)]
struct Gait(Handle<AnimationGraph>, Vec<AnimationNodeIndex>);

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct Twill {
    #[uniform(100)]
    weave: f32,
}
impl MaterialExtension for Twill {
    fn fragment_shader() -> ShaderRef {
        "downs_cloth.wgsl".into()
    }
}
type Wool = ExtendedMaterial<StandardMaterial, Twill>;

fn spawn(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fabric: ResMut<Assets<Wool>>,
    suns: Query<&DirectionalLight>,
    view: Res<View>,
    state: Res<SceneState>,
) {
    if suns.is_empty() {
        commands.spawn((Sun, DirectionalLight::default()));
    }
    // First-person benchmark runs need neither a skeleton nor dynamic meshes.
    if state.smoke && !view.third {
        return;
    }
    let path = "Male_Adult_05.glb";
    let (graph, clips) = AnimationGraph::from_clips(
        [0, 1, 2].map(|i| assets.load(GltfAssetLabel::Animation(i).from_asset(path))),
    );
    commands.insert_resource(Gait(graphs.add(graph), clips));
    let (cloth, mesh) = Cloth::tailored();
    let mat = fabric.add(Wool {
        base: StandardMaterial {
            perceptual_roughness: 0.96,
            reflectance: 0.12,
            double_sided: true,
            cull_mode: None,
            ..default()
        },
        extension: Twill { weave: 1. },
    });
    commands
        .spawn((
            Hiker,
            SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(path))),
            Visibility::Hidden,
        ))
        .with_child((
            cloth,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(mat),
            bevy::camera::visibility::NoFrustumCulling,
        ));
    for (gear, file) in [
        (Gear::Barrel, "torch.glb#Scene0"),
        (Gear::Hand, "grip05.glb#Scene0"),
    ] {
        commands.spawn((gear, SceneRoot(assets.load(file)), Visibility::Hidden));
    }
    let color = Color::srgb(1., 0.75, 0.49);
    commands.spawn((
        Gear::Spill,
        PointLight {
            color,
            intensity: 0.,
            range: 4.,
            radius: 0.09,
            ..default()
        },
    ));
    commands.spawn((
        Gear::Cone,
        SpotLight {
            color,
            intensity: 0.,
            range: 24.,
            inner_angle: 0.18,
            outer_angle: 0.51,
            ..default()
        },
    ));
}

fn weights(speed: f32) -> [f32; 3] {
    let walk = super::smoothstep(0.02, 1.32, speed);
    let run = super::smoothstep(1.76, 4.03, speed);
    [1. - walk, walk - run, run]
}

fn locomotion(
    mut commands: Commands,
    view: Res<View>,
    gait: Option<Res<Gait>>,
    cam: Single<&Transform, (With<DownsCamera>, Without<Hiker>)>,
    mut model: Query<(Entity, &mut Transform, &mut Visibility), With<Hiker>>,
    parents: Query<&ChildOf>,
    mut players: Query<(Entity, &mut AnimationPlayer, Option<&AnimationGraphHandle>)>,
) {
    let Some(gait) = gait else { return };
    let Ok((root, mut tr, mut vis)) = model.single_mut() else {
        return;
    };
    let show = view.arm > 0.25 && cam.translation.distance(view.base + Vec3::Y * 1.35) > 0.72;
    *vis = if show {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let speed = view.velocity.length();
    let forward = view.facing * Vec3::Z;
    let p = view.base.xz();
    let slope = terrain_height(p + forward.xz() * 0.5) - terrain_height(p - forward.xz() * 0.5);
    let lean = (speed * 0.024 - slope.atan() * 0.32).clamp(-0.18, 0.25);
    tr.translation = view.base;
    tr.rotation = view.facing * Quat::from_rotation_x(lean);
    // Keep the pelvis above the feet when leaning.
    tr.translation.z -= forward.z * lean.sin() * 0.9;
    tr.translation.x -= forward.x * lean.sin() * 0.9;
    for (entity, mut player, graph) in &mut players {
        if !parents.iter_ancestors(entity).any(|e| e == root) {
            continue;
        }
        if graph.is_none() {
            commands
                .entity(entity)
                .insert(AnimationGraphHandle(gait.0.clone()));
        }
        let blend = weights(speed);
        let cycle = (speed / (1.63 + 1.69 * blend[2])).clamp(0.56, 1.65);
        for (i, node) in gait.1.iter().enumerate() {
            player
                .play(*node)
                .repeat()
                .set_weight(blend[i])
                .set_speed([1., cycle * 1.1, cycle * 0.8][i]);
        }
    }
}

fn lighting(
    state: Res<SceneState>,
    weather: Res<WeatherState>,
    menu: Res<super::menu::MenuState>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut view: ResMut<View>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut ambient: ResMut<AmbientLight>,
) {
    let tod = state.time_of_day();
    view.torch.update(
        tod.day,
        !menu.is_open() && keys.just_pressed(KeyCode::KeyF),
        time.delta_secs().min(0.05),
    );
    let Ok((mut light, mut tr)) = sun.single_mut() else {
        return;
    };
    let gold = (1. - super::smoothstep(0.08, 0.39, tod.light_dir.y)) * tod.day;
    tr.look_to(-tod.light_dir, Vec3::Y);
    light.color = Color::linear_rgb(
        0.39 + 0.61 * tod.day,
        0.59 + 0.35 * tod.day - 0.46 * gold,
        1. - 0.18 * tod.day - 0.58 * gold,
    );
    light.illuminance = (870. + tod.day * 13200.) * (1. - weather.overcast * 0.76);
    ambient.color = Color::linear_rgb(
        0.39 + 0.55 * tod.day,
        0.60 + 0.38 * tod.day - 0.16 * gold,
        1. - 0.29 * gold,
    );
    ambient.brightness = 820. + tod.day * (1320. - 560. * weather.overcast);
}

// Sample this frame's animated bones before Bevy propagates transforms.
fn world(e: Entity, parents: &Query<&ChildOf>, local: &Query<&mut Transform>) -> Transform {
    let mut t = *local.get(e).unwrap();
    for parent in parents.iter_ancestors(e) {
        if let Ok(p) = local.get(parent) {
            t = p.mul_transform(t);
        }
    }
    t
}

fn reach(
    chain: [Entity; 3],
    goal: Vec3,
    pole: Vec3,
    weight: f32,
    parents: &Query<&ChildOf>,
    local: &mut Query<&mut Transform>,
) {
    let [a, b, c] = chain.map(|e| world(e, parents, local).translation);
    let upper = b.distance(a);
    let lower = c.distance(b);
    let dir = (goal - a).normalize_or_zero();
    if dir == Vec3::ZERO || upper.min(lower) < 0.001 {
        return;
    }
    let d = goal
        .distance(a)
        .clamp((upper - lower).abs() + 0.0001, upper + lower - 0.0001);
    let along = (upper * upper - lower * lower + d * d) / (2. * d);
    let elbow = a
        + dir * along
        + (pole - dir * dir.dot(pole)).normalize_or_zero()
            * (upper * upper - along * along).max(0.).sqrt();
    for (i, target) in [(0, elbow), (1, a + dir * d)] {
        let joint = world(chain[i], parents, local);
        let before = world(chain[i + 1], parents, local).translation - joint.translation;
        let after = target - joint.translation;
        if before.length_squared() < 1e-8 || after.length_squared() < 1e-8 {
            continue;
        }
        let delta = Quat::from_rotation_arc(before.normalize(), after.normalize());
        let mut bone = local.get_mut(chain[i]).unwrap();
        let desired = bone.rotation * joint.rotation.inverse() * delta * joint.rotation;
        bone.rotation = bone.rotation.slerp(desired.normalize(), weight);
    }
}

#[derive(Default)]
struct Rig {
    bones: std::collections::HashMap<String, Entity>,
    fingers: Vec<(Entity, Quat)>,
}
impl Rig {
    fn bind(
        &mut self,
        root: Entity,
        names: &Query<(Entity, &Name)>,
        parents: &Query<&ChildOf>,
    ) -> bool {
        if self.bones.is_empty() {
            for (e, name) in names {
                let Some(bone) = name.as_str().strip_prefix("Bip01 ") else {
                    continue;
                };
                if !parents.iter_ancestors(e).any(|id| id == root) {
                    continue;
                }
                if let Some(id) = bone.strip_prefix("R Finger") {
                    let k = id
                        .as_bytes()
                        .get(1)
                        .map_or(0, |n| (n - b'0') as usize)
                        .min(2);
                    let angles = if id.starts_with('0') {
                        [0.65, 0.52, 0.67]
                    } else {
                        [1.05, 1.34, 0.84]
                    };
                    self.fingers.push((e, Quat::from_rotation_z(angles[k])));
                }
                self.bones.insert(bone.to_string(), e);
            }
        }
        self.bones.contains_key("Neck")
    }
}

#[derive(Default, Clone, Copy)]
struct Capsule(Vec3, Vec3, f32);

impl Capsule {
    fn project(&self, p: &mut Vec3) {
        let ab = self.1 - self.0;
        let center =
            self.0 + ab * (((*p - self.0).dot(ab) / ab.length_squared().max(1e-8)).clamp(0., 1.));
        let delta = *p - center;
        if delta.length_squared() < self.2 * self.2 {
            *p = center + delta.try_normalize().unwrap_or(Vec3::NEG_Z) * self.2;
        }
    }
}

#[derive(Default)]
struct Fit {
    neck: Vec3,
    shoulders: Quat,
    head: Vec3,
    gaze: Quat,
    body: [Capsule; 8],
}

#[allow(clippy::too_many_arguments)]
fn pose(
    view: Res<View>,
    mut state: ResMut<SceneState>,
    time: Res<Time>,
    mut rig: Local<Rig>,
    hikers: Query<(Entity, &Visibility), With<Hiker>>,
    parents: Query<&ChildOf>,
    names: Query<(Entity, &Name)>,
    mut transforms: Query<&mut Transform>,
    camera: Single<Entity, With<DownsCamera>>,
    mut gear: Query<
        (
            Entity,
            &Gear,
            &mut Visibility,
            Option<&mut PointLight>,
            Option<&mut SpotLight>,
        ),
        Without<Hiker>,
    >,
    mut pool: Single<(&Projection, &mut beam::Pool), With<DownsCamera>>,
    mut cloth: Query<&mut Cloth>,
) {
    let Ok((root, vis)) = hikers.single() else {
        return;
    };
    let visible = *vis != Visibility::Hidden && rig.bind(root, &names, &parents);
    let cam = *transforms.get(*camera).unwrap();
    let mut lamp = Transform::from_translation(
        cam.translation + *cam.forward() * 0.48 + *cam.right() * 0.19 - *cam.up() * 0.16,
    )
    .looking_at(cam.translation + *cam.forward() * 10., *cam.up());
    let w = view.torch.amount;
    if visible {
        let bones = &rig.bones;
        let model = *transforms.get(root).unwrap();
        let forward = view.facing * Vec3::Z;
        let mut contact = None;
        for side in [
            ["L Thigh", "L Calf", "L Foot"],
            ["R Thigh", "R Calf", "R Foot"],
        ] {
            let chain = side.map(|name| bones[name]);
            let foot = world(chain[2], &parents, &transforms).translation;
            let ground = terrain_height(foot.xz());
            let rise = ground - view.base.y;
            let mut target = foot + Vec3::Y * rise;
            target.y = target.y.max(ground + 0.104);
            let ankle = world(chain[2], &parents, &transforms).rotation;
            reach(
                chain,
                target,
                forward,
                super::smoothstep(0.24, 0.10, foot.y - view.base.y),
                &parents,
                &mut transforms,
            );
            let parent = world(chain[1], &parents, &transforms).rotation;
            transforms.get_mut(chain[2]).unwrap().rotation = parent.inverse() * ankle;
            if contact.is_none_or(|(_, y)| foot.y < y) {
                contact = Some((foot.xz(), foot.y));
            }
        }
        if let Some((p, _)) = contact
            && view.velocity.length() > 0.22
            && p.distance(state.last_step) > 0.48
        {
            let i = state.trail_idx;
            state.last_step = p;
            state.trail[i] = Vec4::new(p.x, p.y, 1., 0.);
            state.trail_idx = (i + 1) % 4;
        }
        if w > 0.005 {
            let chain = ["R UpperArm", "R Forearm", "R Hand"].map(|name| bones[name]);
            let shoulder = world(chain[0], &parents, &transforms).translation;
            let look = view.facing.inverse() * *cam.forward();
            let yaw = look.x.atan2(look.z).clamp(-0.83, 0.83);
            let pitch = (look.y - 0.14).clamp(-0.6, 0.6).asin();
            let aim = view.facing * Quat::from_euler(EulerRot::YXZ, yaw, -pitch, 0.) * Vec3::Z;
            let right = view.facing * Vec3::NEG_X;
            let goal = shoulder + aim * 0.43 + right * 0.236 - Vec3::Y * 0.098;
            reach(
                chain,
                goal,
                right * 0.57 - Vec3::Y,
                w,
                &parents,
                &mut transforms,
            );
            let basis = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Y, Vec3::NEG_X, Vec3::NEG_Z));
            let rotation = Transform::IDENTITY.looking_to(aim, Vec3::Y).rotation;
            let desired =
                world(chain[1], &parents, &transforms).rotation.inverse() * rotation * basis;
            let mut hand = transforms.get_mut(chain[2]).unwrap();
            hand.rotation = hand.rotation.slerp(desired, w);
            for &(e, curl) in &rig.fingers {
                let mut finger = transforms.get_mut(e).unwrap();
                finger.rotation = finger.rotation.slerp(curl, w);
            }
            let wrist = world(chain[2], &parents, &transforms);
            lamp.translation = wrist.transform_point(Vec3::new(8.2, 3.45, 0.));
            lamp.rotation = wrist.rotation * basis.inverse();
        }
        let joint = |name: &str| {
            model.rotation.inverse()
                * (world(bones[name], &parents, &transforms).translation - model.translation)
        };
        let neck = joint("Neck");
        let head = joint("Head");
        let l = joint("L UpperArm");
        let r = joint("R UpperArm");
        let axis = (l - r).normalize();
        let back = axis.cross(neck - joint("Spine1")).normalize();
        let shoulders = Quat::from_mat3(&Mat3::from_cols(axis, back.cross(axis), back));
        let eyes = (joint("LEye") + joint("REye")) * 0.5;
        let gaze = Quat::from_rotation_y((eyes.x - head.x).atan2(eyes.z - head.z));
        let mut cloth = cloth.single_mut().unwrap();
        cloth.fit = Some(Fit {
            neck,
            shoulders,
            head,
            gaze,
            body: [
                Capsule(joint("Pelvis"), joint("Spine2"), 0.192),
                Capsule(l, r, 0.103),
                Capsule(l, joint("L Forearm"), 0.084),
                Capsule(r, joint("R Forearm"), 0.084),
                Capsule(joint("L Thigh"), joint("L Calf"), 0.121),
                Capsule(joint("R Thigh"), joint("R Calf"), 0.121),
                Capsule(joint("L Calf"), joint("L Foot"), 0.088),
                Capsule(joint("R Calf"), joint("R Foot"), 0.088),
            ],
        });
    }
    let t = time.elapsed_secs();
    let power = w * (1. + 0.025 * (t * 15.1).sin() + 0.013 * (t * 23.7).sin());
    let lens = lamp.translation + *lamp.forward() * 0.118;
    for (e, piece, mut visibility, point, spot) in &mut gear {
        *visibility = if w > 0.005 && (*piece != Gear::Hand || !visible) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let mut tf = transforms.get_mut(e).unwrap();
        *tf = lamp;
        match piece {
            Gear::Hand => (),
            Gear::Barrel => tf.rotate_local_y(PI),
            Gear::Cone => {
                tf.translation = lens;
                spot.unwrap().intensity = power * 110000.;
            }
            Gear::Spill => {
                tf.translation += *lamp.right() * 0.21 + *lamp.up() * 0.08;
                point.unwrap().intensity = power * 5400.;
            }
        }
    }
    let tod = state.time_of_day();
    let (proj, ref mut mat) = *pool;
    mat.world_from_clip = cam.to_matrix() * proj.get_clip_from_view().inverse();
    mat.sun = tod.light_dir.extend(tod.day);
    mat.walker = view.base.extend(visible as u8 as f32);
    mat.lamp = lens.extend(power);
    mat.beam = lamp.forward().as_vec3().extend(tod.day);
}

struct Particle {
    rest: Vec3,
    p: Vec3,
    old: Vec3,
    kind: u8,
    loose: f32,
}
#[derive(Component, Default)]
struct Cloth {
    particles: Vec<Particle>,
    links: Vec<(usize, usize, f32)>,
    fit: Option<Fit>,
    initialized: bool,
    accumulator: f32,
}
const STEP: f32 = 1. / 90.;
impl Cloth {
    fn tailored() -> (Self, Mesh) {
        let mut cloth = Self::default();
        let mut indices = Vec::new();
        let mut uv = Vec::new();
        let mut colors = Vec::new();
        let mut data = &include_bytes!("../../assets/downs_tailoring.bin")[..];
        while !data.is_empty() {
            let kind = data[0];
            let width = data[1] as usize;
            let rows = data[2] as usize;
            data = &data[3..];
            for j in 0..rows {
                for i in 0..width {
                    let [x, y, z, shade] = std::array::from_fn(|k| {
                        f32::from_le_bytes(data[4 * k..4 * k + 4].try_into().unwrap())
                    });
                    data = &data[16..];
                    let rest = Vec3::new(x, y, z);
                    let t = j as f32 / (rows - 1) as f32;
                    let u = i as f32 / (width - 1) as f32;
                    let loose = match kind {
                        0 => super::smoothstep(0.025, 0.8, t),
                        1 | 4 => t * t * 0.23,
                        2 => t * t * 0.04,
                        _ => super::smoothstep(0.23, 1., t),
                    };
                    let k = cloth.particles.len();
                    cloth.particles.push(Particle {
                        rest,
                        p: rest,
                        old: rest,
                        kind,
                        loose,
                    });
                    uv.push([kind as f32 * 2. + u, t]);
                    colors.push([shade, shade, shade, 1.]);
                    let mut link = |a: usize, b: usize| {
                        cloth.links.push((
                            a,
                            b,
                            cloth.particles[a].rest.distance(cloth.particles[b].rest),
                        ))
                    };
                    if i > 0 {
                        link(k, k - 1);
                    }
                    if j > 0 {
                        link(k, k - width);
                    }
                    if j > 0 && i > 0 {
                        link(k, k - width - 1);
                        link(k - 1, k - width);
                        let a = k as u32;
                        let b = a - width as u32;
                        indices.extend([b - 1, b, a, b - 1, a, a - 1]);
                    }
                }
            }
        }
        let vertices = cloth
            .particles
            .iter()
            .map(|v| v.p.to_array())
            .collect::<Vec<_>>();
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices));
        mesh.compute_smooth_normals();
        (cloth, mesh)
    }

    fn step(&mut self, fit: &Fit, wind: Vec3, speed: f32, time: f32) {
        let scalp = Capsule(
            fit.head + Vec3::Y * 0.062,
            fit.head + Vec3::Y * 0.132,
            0.093,
        );
        for v in &mut self.particles {
            let hair = v.kind == 3;
            let goal = if hair {
                fit.head + fit.gaze * v.rest
            } else {
                fit.neck + fit.shoulders * v.rest
            };
            if !self.initialized || v.loose == 0. {
                v.p = goal;
                v.old = goal;
                continue;
            }
            let flutter = (v.rest.x * 12. + v.rest.y * 6. + time * 5.7).sin();
            let air =
                wind * (3.8 + flutter * 1.15) + Vec3::new(0., speed * 0.75 - 2.3, -speed * 2.65);
            let (stiffness, drag) = match v.kind {
                0 => (23. + 180. * (1. - v.loose).powi(3), 0.94),
                1 | 4 => (480., 0.85),
                2 => (820., 0.81),
                _ => (410., 0.91),
            };
            let force = air * v.loose + (goal - v.p) * stiffness;
            let next = v.p + (v.p - v.old) * drag + force * STEP * STEP;
            v.old = v.p;
            v.p = next;
        }
        self.initialized = true;
        for _ in 0..3 {
            for &(i, j, rest) in &self.links {
                let a = &self.particles[i];
                let b = &self.particles[j];
                let total = a.loose + b.loose;
                if total == 0. {
                    continue;
                }
                let delta = b.p - a.p;
                let correction = delta * ((1. - rest / delta.length().max(0.00001)) * 0.82 / total);
                let (wa, wb) = (a.loose, b.loose);
                self.particles[i].p += correction * wa;
                self.particles[j].p -= correction * wb;
            }
            for v in &mut self.particles {
                if v.loose == 0. {
                    continue;
                }
                if v.kind == 3 {
                    scalp.project(&mut v.p);
                } else if v.kind < 2 {
                    for c in &fit.body {
                        c.project(&mut v.p);
                    }
                    if v.kind == 0 {
                        // Keep the sheet on the back side of the hips during a reversal.
                        let waist = fit.body[0].0;
                        let hip = 1. - super::smoothstep(0.12, 0.38, (waist.y - v.p.y).abs());
                        v.p.z = v.p.z.min(waist.z - 0.13 - hip * 0.075);
                    }
                }
            }
        }
    }
}

fn simulate(
    time: Res<Time>,
    view: Res<View>,
    wind: Res<WindField>,
    weather: Res<WeatherState>,
    images: Res<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut garments: Query<(&mut Cloth, &Mesh3d)>,
) {
    let Ok((mut cloth, handle)) = garments.single_mut() else {
        return;
    };
    let Some(fit) = cloth.fit.take() else {
        cloth.initialized = false;
        return;
    };
    let uv = ((view.base.xz() - wind.center) / WIND_SPAN + Vec2::splat(0.5)) * WIND_GRID as f32;
    let flow = images
        .get(&wind.texture)
        .and_then(|img| img.get_color_at(uv.x as u32, uv.y as u32).ok())
        .map(|color| {
            let c = color.to_linear();
            Vec2::new(c.red, c.green) * (1. + c.blue * 0.35)
        })
        .unwrap_or(wind.main_dir * wind.strength)
        * weather.wind_boost();
    let air = view.facing.inverse() * Vec3::new(flow.x, 0., flow.y);
    cloth.accumulator += time.delta_secs().min(0.067);
    while cloth.accumulator >= STEP || !cloth.initialized {
        cloth.step(&fit, air, view.velocity.length().min(5.), wind.time);
        cloth.accumulator = (cloth.accumulator - STEP).max(0.);
    }
    if let Some(mesh) = meshes.get_mut(handle) {
        if let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            for (p, v) in positions.iter_mut().zip(&cloth.particles) {
                *p = v.p.to_array();
            }
        }
        mesh.compute_smooth_normals();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capsule_handles_axis_endcaps_and_clear_points() {
        let capsule = Capsule(Vec3::ZERO, Vec3::Y, 0.18);
        for mut p in [Vec3::Y * 0.55, Vec3::Y * 1.01, Vec3::new(0.04, 0.4, 0.08)] {
            capsule.project(&mut p);
            let nearest = Vec3::Y * p.y.clamp(0., 1.);
            assert!((p.distance(nearest) - 0.18).abs() < 0.00001);
        }
        let mut free = Vec3::X;
        capsule.project(&mut free);
        assert_eq!(free, Vec3::X);
    }

    #[test]
    fn verlet_gust_moves_hems_and_hair_while_pins_hold() {
        let fit = Fit {
            neck: Vec3::Y * 1.52,
            head: Vec3::Y * 1.59,
            body: [Capsule(Vec3::Y * 0.9, Vec3::Y * 1.34, 0.18); 8],
            ..default()
        };
        let sample = |flow, speed| {
            let (mut cloth, _) = Cloth::tailored();
            for i in 0..75 {
                cloth.step(&fit, flow, speed, i as f32 * STEP);
            }
            let mut result = [Vec3::ZERO; 2];
            let mut counts = [0.; 2];
            for p in &cloth.particles {
                assert!(p.p.is_finite());
                if p.loose == 0. {
                    let anchor = if p.kind == 3 { fit.head } else { fit.neck };
                    assert!(p.p.distance(anchor + p.rest) < 0.00001);
                }
                if p.loose > 0.95 && (p.kind == 0 || p.kind == 3) {
                    let i = (p.kind == 3) as usize;
                    result[i] += p.p;
                    counts[i] += 1.;
                    if p.kind == 0 {
                        assert!(p.p.z < -0.12);
                    }
                }
            }
            [result[0] / counts[0], result[1] / counts[1]]
        };
        let calm = sample(Vec3::ZERO, 0.);
        let gust = sample(Vec3::X * 1.8, 0.);
        let running = sample(Vec3::ZERO, 4.4);
        assert!(gust[0].x - calm[0].x > 0.04);
        assert!(gust[1].x - calm[1].x > 0.001);
        assert!(running[0].z < calm[0].z - 0.1);
    }

    #[test]
    fn camera_retracts_before_terrain() {
        for p in [
            Vec2::new(-58., 42.),
            Vec2::new(3., -57.),
            Vec2::new(56., 104.),
        ] {
            let pivot = Vec3::new(p.x, terrain_height(p) + 1.23, p.y);
            for dir in [Vec3::NEG_Y, Vec3::new(0.5, -0.75, 0.5), Vec3::X, Vec3::Z] {
                let end = clear_boom(pivot, pivot + dir * 2.58);
                assert!(end.y >= terrain_height(end.xz()) + 0.28);
                if dir == Vec3::NEG_Y {
                    assert!(end.distance(pivot) < 1.);
                }
            }
        }
    }

    #[test]
    fn gait_weights_are_continuous_and_normalized() {
        assert_eq!(weights(0.), [1., 0., 0.]);
        assert_eq!(weights(1.65), [0., 1., 0.]);
        assert_eq!(weights(4.6), [0., 0., 1.]);
        let mut last = weights(0.);
        for i in 0..600 {
            let w = weights(i as f32 * 0.01);
            assert!((w.iter().sum::<f32>() - 1.).abs() < 1e-5);
            for j in 0..3 {
                assert!(w[j] >= 0. && (w[j] - last[j]).abs() < 0.02);
            }
            last = w;
        }
    }

    #[test]
    fn manual_torch_override_lasts_until_next_light_transition() {
        let mut lamp = Torch::default();
        for (day, toggle, on) in [
            (1., false, false),
            (1., true, true),
            (1., true, false),
            (0.3, false, true),
            (0., true, false),
            (0., false, false),
            (0.5, false, false),
            (1., false, false),
            (0., false, true),
            (1., false, false),
        ] {
            lamp.update(day, toggle, 0.016);
            assert_eq!(lamp.on, on);
        }
    }
}
