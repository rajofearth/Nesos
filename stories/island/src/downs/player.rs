//! Rocketbox athletic locomotion, SmoothCam 3P camera, traveler aura styling,
//! grounded contact shadow, and post-animation secondary motion.
use super::{
    DownsCamera, SceneState,
    river_life::RiverStone,
    terrain_height,
    weather::WeatherState,
    wind::{WIND_GRID, WIND_SPAN, WindField},
    woods::Woods,
};
use bevy::{
    app::AnimationSystems,
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::ShaderRef,
    transform::TransformSystems,
};
use std::{collections::HashSet, f32::consts::PI};

pub(super) mod beam;
pub struct PlayerPlugin;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharacterChoice(pub bool); // false = Traveler, true = Ranger

pub const WALK_SPEED: f32 = 2.3;
pub const CROUCH_SPEED: f32 = 2.6;
pub const JOG_SPEED: f32 = 5.8;
pub const SPRINT_SPEED: f32 = 11.2;
pub const FLY_SPEED: f32 = 18.0;
pub const FLY_TURBO_SPEED: f32 = 48.0;

pub const JUMP_VELOCITY: f32 = 6.8;
pub const GRAVITY: f32 = 18.5;
pub const COYOTE_TIME: f32 = 0.14;
pub const JUMP_BUFFER_TIME: f32 = 0.12;
pub const WATER_Y: f32 = 0.0;
pub const STAND_EYE_HEIGHT: f32 = 1.75;
pub const CROUCH_DROP: f32 = 0.50;
pub const PLAYER_RADIUS: f32 = 0.34;
pub const BOULDER_STEP_UP: f32 = 0.42;
pub const FREE_FLY_MIN_CLEARANCE: f32 = 0.55;
pub const CAMERA_BOOM_MIN_CLEARANCE: f32 = 0.35;

/// World-space collider derived from a spawned `RiverStone` boulder entity.
#[derive(Clone, Copy, Debug)]
pub struct BoulderCollider {
    pub pos: Vec2,
    pub radius: f32,
    pub base_y: f32,
    pub top_y: f32,
}

impl BoulderCollider {
    pub fn from_stone(tr: &Transform, stone: &RiverStone) -> Self {
        Self {
            pos: tr.translation.xz(),
            radius: stone.radius,
            base_y: tr.translation.y,
            top_y: tr.translation.y + 0.86 * tr.scale.y,
        }
    }

    /// Rounded dome surface height at `xz` when standing within the boulder's footprint.
    pub fn surface_y(&self, xz: Vec2) -> Option<f32> {
        let r = self.radius.max(0.05);
        let d = xz.distance(self.pos);
        if d > r * 0.96 {
            return None;
        }
        let u = (d / r).clamp(0.0, 1.0);
        let dome = (1.0 - u * u * 0.82).max(0.0).sqrt();
        Some(self.base_y + (self.top_y - self.base_y) * (0.28 + 0.72 * dome))
    }
}

/// Substepped horizontal slide + step/jump-on support against `RiverStone` boulders.
/// Tall boulders push the player cleanly around `radius + PLAYER_RADIUS`; low stones or
/// boulders cleared by jumping return `Some(surface_y)` so the player can stand on top.
pub fn resolve_boulder_collision(
    prev_xz: Vec2,
    next_xz: Vec2,
    foot_y: f32,
    boulders: &[BoulderCollider],
) -> (Vec2, Option<f32>) {
    if boulders.is_empty() {
        return (next_xz, None);
    }
    let motion = next_xz - prev_xz;
    let steps = (motion.length() / 0.12).ceil().max(1.0) as usize;
    let mut p = prev_xz;
    let step = motion / steps as f32;
    for _ in 0..steps {
        // Keep slide corrections even on the final step of a long frame.
        let mut q = p + step;
        for b in boulders {
            if b.top_y < -0.52 {
                continue;
            }
            if foot_y + BOULDER_STEP_UP >= b.top_y
                || b.surface_y(p)
                    .is_some_and(|y| foot_y + BOULDER_STEP_UP >= y)
            {
                continue;
            }
            let min_r = b.radius + PLAYER_RADIUS;
            let delta = q - b.pos;
            if delta.length_squared() < min_r * min_r {
                let normal = delta
                    .try_normalize()
                    .or_else(|| (p - b.pos).try_normalize())
                    .unwrap_or(Vec2::X);
                q = b.pos + normal * min_r;
            }
        }
        p = q;
    }

    let mut support_y: Option<f32> = None;
    for b in boulders {
        if b.top_y < -0.52 {
            continue;
        }
        if let Some(sy) = b.surface_y(p)
            && (foot_y + BOULDER_STEP_UP >= b.top_y || foot_y + BOULDER_STEP_UP >= sy)
        {
            support_y = Some(support_y.map_or(sy, |cur| cur.max(sy)));
        }
    }
    (p, support_y)
}

/// Minimum allowed Free-Fly altitude at `xz` — strictly `>= terrain_height(xz) + 0.55`
/// with 4-point slope neighborhood protection so the near plane never clips into hills.
pub fn free_fly_floor(xz: Vec2) -> f32 {
    let h_c = terrain_height(xz);
    let h_nb = h_c
        .max(terrain_height(xz + Vec2::new(0.65, 0.0)))
        .max(terrain_height(xz + Vec2::new(-0.65, 0.0)))
        .max(terrain_height(xz + Vec2::new(0.0, 0.65)))
        .max(terrain_height(xz + Vec2::new(0.0, -0.65)));
    (h_c + FREE_FLY_MIN_CLEARANCE).max(h_nb + CAMERA_BOOM_MIN_CLEARANCE)
}

/// Minimum allowed 3P camera boom altitude at `xz` — strictly `>= terrain_height(xz) + 0.35`.
pub fn camera_terrain_floor(xz: Vec2) -> f32 {
    let h_c = terrain_height(xz);
    let h_nb = h_c
        .max(terrain_height(xz + Vec2::new(0.45, 0.0)))
        .max(terrain_height(xz + Vec2::new(-0.45, 0.0)))
        .max(terrain_height(xz + Vec2::new(0.0, 0.45)))
        .max(terrain_height(xz + Vec2::new(0.0, -0.45)));
    (h_c + CAMERA_BOOM_MIN_CLEARANCE).max(h_nb + 0.25)
}

/// Smoothly fades foot contact shadow to 0.0 whenever wading in water (`base_y < 0.08`).
pub fn water_shadow_fade(base_y: f32) -> f32 {
    super::smoothstep(0.08, 0.28, base_y)
}

/// Final contact-shadow disc opacity (strictly 0.0 while wading or flying).
pub fn contact_shadow_alpha(base_y: f32, air_h: f32, day: f32, flying: bool) -> f32 {
    if flying || base_y < 0.08 {
        return 0.0;
    }
    (1.0 - air_h * 0.22).clamp(0.0, 1.0) * (0.58 + 0.42 * day) * water_shadow_fade(base_y)
}

fn sync_boulder_colliders(mut view: ResMut<View>, stones: Query<(&Transform, &RiverStone)>) {
    view.boulders.clear();
    for (tr, stone) in &stones {
        view.boulders.push(BoulderCollider::from_stone(tr, stone));
    }
}

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        beam::install(app);
        let smoke = std::env::args().any(|a| a == "--smoke");
        let aerial = super::deck_study::enabled() || std::env::args().any(|a| a == "--coast-aerial" || a == "--north");
        let saved_third = if smoke {
            false
        } else {
            super::menu::SavedSettings::load_from_disk().third_person
        };
        app.add_plugins(MaterialPlugin::<Wool>::default())
            .insert_resource(CharacterChoice(saved_ranger()))
            .insert_resource(View {
                third: std::env::args().any(|a| a == "--third") || saved_third,
                portrait: smoke && std::env::args().any(|a| a == "--portrait"),
                stride: smoke && std::env::args().any(|a| a == "--stride"),
                grounded: !aerial,
                flying: aerial,
                boom_clear: 1.0,
                ..default()
            })
            .add_systems(PostStartup, spawn)
            .add_systems(Update, sync_character_choice)
            .add_systems(Update, sync_boulder_colliders.before(super::control))
            .add_systems(
                Update,
                (locomotion, lighting, camera_fov, style_traveler).after(super::control),
            )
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

fn saved_ranger() -> bool {
    std::env::args().any(|a| a == "--ranger")
        || (!std::env::args().any(|a| a == "--smoke")
            && super::menu::SavedSettings::load_from_disk().ranger)
}

#[allow(clippy::too_many_arguments)]
fn sync_character_choice(
    mut commands: Commands,
    choice: Res<CharacterChoice>,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fabric: ResMut<Assets<Wool>>,
    gait: Option<ResMut<Gait>>,
    mut hikers: Query<(Entity, &mut SceneRoot, &Hiker), Without<Gear>>,
    cloths: Query<Entity, With<ClothAvatar>>,
    mut hands: Query<(&Gear, &mut SceneRoot), Without<Hiker>>,
) {
    if !choice.is_changed() {
        return;
    }
    let Some(mut gait) = gait else {
        return;
    };
    let Ok((root, mut scene, old_choice)) = hikers.single_mut() else {
        return;
    };
    if old_choice.0 == choice.0 {
        return;
    }
    let ranger = choice.0;
    let path = avatar_path(ranger);
    *scene = SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(path)));
    commands.entity(root).insert(Hiker(ranger));
    for entity in &cloths {
        commands.entity(entity).despawn();
    }
    commands
        .entity(root)
        .with_child(avatar_hair(ranger, &mut meshes, &mut fabric));
    for (gear, mut scene) in &mut hands {
        if *gear == Gear::Hand {
            *scene = SceneRoot(assets.load(if ranger {
                "grip04.glb#Scene0"
            } else {
                "grip05.glb#Scene0"
            }));
        }
    }
    let (graph, clips) = AnimationGraph::from_clips(
        [0, 1, 2].map(|i| assets.load(GltfAssetLabel::Animation(i).from_asset(path))),
    );
    gait.0 = graphs.add(graph);
    gait.1 = clips;
}

fn avatar_path(ranger: bool) -> &'static str {
    if ranger {
        "Female_Adult_04.glb"
    } else {
        "Male_Adult_05.glb"
    }
}
fn avatar_hair(ranger: bool, meshes: &mut Assets<Mesh>, fabric: &mut Assets<Wool>) -> impl Bundle {
    let (cloth, mesh) = Cloth::tailored(ranger);
    let mat = fabric.add(Wool {
        base: StandardMaterial {
            perceptual_roughness: 0.96,
            reflectance: 0.12,
            double_sided: true,
            cull_mode: None,
            ..default()
        },
        extension: Twill {
            weave: if ranger { 2.0 } else { 1.0 },
        },
    });
    (
        ClothAvatar,
        cloth,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(mat),
        bevy::camera::visibility::NoFrustumCulling,
    )
}

fn help(view: Res<View>, mut hud: Single<&mut Text, With<super::HudText>>) {
    if hud.is_changed() && hud.0.contains("VSync [V]") {
        hud.0 = hud
            .0
            .replace("VSync [V]", "View [V]   Torch [F]   VSync [F2]");
    }
    if view.flying && !hud.0.is_empty() && !hud.0.contains("FLY [F3]") {
        hud.0.push_str("  |  FLY [F3]");
    } else if !view.flying && hud.0.contains("  |  FLY [F3]") {
        hud.0 = hud.0.replace("  |  FLY [F3]", "");
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Spring1D {
    value: f32,
    vel: f32,
}

impl Spring1D {
    fn reset(&mut self, value: f32) {
        self.value = value;
        self.vel = 0.0;
    }

    fn step(&mut self, target: f32, omega: f32, dt: f32) -> f32 {
        if dt <= 0.0 {
            return self.value;
        }
        let err = self.value - target;
        let b = self.vel + omega * err;
        let decay = (-omega * dt).exp();
        self.value = target + (err + b * dt) * decay;
        self.vel = (self.vel - b * omega * dt) * decay;
        self.value
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Spring2D {
    value: Vec2,
    vel: Vec2,
}

impl Spring2D {
    fn reset(&mut self, value: Vec2) {
        self.value = value;
        self.vel = Vec2::ZERO;
    }

    fn step(&mut self, target: Vec2, omega: f32, dt: f32) -> Vec2 {
        if dt <= 0.0 {
            return self.value;
        }
        let err = self.value - target;
        let b = self.vel + omega * err;
        let decay = (-omega * dt).exp();
        self.value = target + (err + b * dt) * decay;
        self.vel = (self.vel - b * omega * dt) * decay;
        self.value
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MoveStance {
    Idle,
    Walk,
    Jog,
    Sprint,
    Crouch,
    FreeFly,
}

#[derive(Clone, Copy, Debug)]
struct CameraProfile {
    right: f32,
    back: f32,
    pivot_y: f32,
    fov_delta: f32,
}

impl MoveStance {
    fn camera_profile(self) -> CameraProfile {
        match self {
            Self::Idle => CameraProfile {
                right: 0.64,
                back: 2.78,
                pivot_y: 1.32,
                fov_delta: 0.0,
            },
            Self::Walk => CameraProfile {
                right: 0.62,
                back: 2.90,
                pivot_y: 1.30,
                fov_delta: 0.0,
            },
            Self::Jog => CameraProfile {
                right: 0.54,
                back: 3.08,
                pivot_y: 1.29,
                fov_delta: 1.5,
            },
            // Centered & pulled back +0.65m with +6° dynamic sprint FOV boost
            Self::Sprint => CameraProfile {
                right: 0.34,
                back: 3.55,
                pivot_y: 1.26,
                fov_delta: 6.0,
            },
            // Lowered stealth framing with subtle -3° FOV pull-in
            Self::Crouch => CameraProfile {
                right: 0.50,
                back: 2.48,
                pivot_y: 0.82,
                fov_delta: -3.0,
            },
            // Sweeping aerial framing for 6-DOF debug free-fly
            Self::FreeFly => CameraProfile {
                right: 0.0,
                back: 4.10,
                pivot_y: 1.28,
                fov_delta: 5.0,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct KeyState {
    walk_held: bool,
    sprint_held: bool,
    crouch_held: bool,
    ascend_held: bool,
    descend_held: bool,
    move_local: Vec3,
}

#[derive(Resource, Default)]
pub struct View {
    pub third: bool,
    portrait: bool,
    stride: bool,
    eye: Option<Transform>,
    base: Vec3,
    velocity: Vec3,
    input: Vec3,
    arm: f32,
    spring: f32,
    facing: Quat,
    torch: Torch,

    // Athletic movement, jump, crouch, and 6-DOF debug free-fly state
    flying: bool,
    fly_pos: Vec3,
    fly_vel: Vec3,
    crouch_toggle: bool,
    crouch: f32,
    foot_y: f32,
    vel_y: f32,
    grounded: bool,
    coyote_timer: f32,
    jump_buffer: f32,
    landing_squash: f32,
    landing_burst: bool,
    keys: KeyState,
    control_active: bool,
    stride_time: f32,

    // Procedural body motion cues
    prev_vel_xz: Vec2,
    prev_yaw: f32,
    bank: f32,
    accel_lean: f32,
    head_yaw: f32,
    head_pitch: f32,

    // SmoothCam separated spring-damper channels
    cam_xz: Spring2D,
    cam_ground_y: Spring1D,
    cam_air_y: Spring1D,
    cam_right: Spring1D,
    cam_back: Spring1D,
    cam_pivot_y: Spring1D,
    cam_fov: Spring1D,
    boom_clear: f32,
    last_cam_xz: Vec2,
    boulders: Vec<BoulderCollider>,
}

impl View {
    fn is_crouching(&self) -> bool {
        !self.flying && (self.crouch_toggle || self.keys.crouch_held)
    }

    pub fn is_flying(&self) -> bool {
        self.flying
    }

    pub fn set_flying(&mut self, flying: bool, cam: &mut Transform) {
        if self.flying != flying {
            self.toggle_free_fly(cam);
        }
    }

    pub fn support_ground_y(&self, xz: Vec2) -> f32 {
        let mut ground = terrain_height(xz).max(-0.55);
        for b in &self.boulders {
            if b.top_y < -0.52 {
                continue;
            }
            if let Some(sy) = b.surface_y(xz)
                && (self.foot_y + BOULDER_STEP_UP >= b.top_y || self.foot_y + BOULDER_STEP_UP >= sy)
            {
                ground = ground.max(sy);
            }
        }
        ground
    }

    fn toggle_free_fly(&mut self, cam: &mut Transform) {
        if self.flying {
            self.flying = false;
            let ground = self.support_ground_y(self.fly_pos.xz());
            self.foot_y = (self.fly_pos.y - STAND_EYE_HEIGHT).max(ground);
            self.vel_y = 0.0;
            self.grounded = (self.foot_y - ground) <= 0.15;
            self.fly_vel = Vec3::ZERO;
            self.input = Vec3::ZERO;
            cam.translation = Vec3::new(
                self.fly_pos.x,
                self.foot_y + STAND_EYE_HEIGHT,
                self.fly_pos.z,
            );
        } else {
            self.flying = true;
            self.crouch_toggle = false;
            self.crouch = 0.0;
            self.vel_y = 0.0;
            self.grounded = false;
            self.jump_buffer = 0.0;
            self.fly_pos = cam.translation;
            self.fly_pos.y = self.fly_pos.y.max(free_fly_floor(self.fly_pos.xz()));
            self.fly_vel = self.velocity;
        }
    }

    pub fn begin(&mut self, keys: &ButtonInput<KeyCode>, cam: &mut Transform, tour: bool) {
        if let Some(eye) = self.eye {
            *cam = eye;
        }
        self.control_active = false;
        if tour {
            self.third = false;
            self.flying = false;
            self.crouch_toggle = false;
            self.crouch = 0.0;
            self.vel_y = 0.0;
            self.grounded = true;
            self.jump_buffer = 0.0;
            self.landing_squash = 0.0;
            self.eye = None;
            self.arm = 0.0;
            self.spring = 0.0;
            self.cam_fov.reset(0.0);
            self.keys = KeyState::default();
            return;
        }

        if keys.just_pressed(KeyCode::KeyV) {
            self.third = !self.third;
            if self.third {
                self.facing = Quat::from_rotation_y(cam.rotation.to_euler(EulerRot::YXZ).0 + PI);
            }
        }

        if keys.just_pressed(KeyCode::F3) || keys.just_pressed(KeyCode::KeyN) {
            self.toggle_free_fly(cam);
        }

        let walk_held = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
        let sprint_held = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        let crouch_held = keys.pressed(KeyCode::ControlLeft);
        let ascend_held = keys.pressed(KeyCode::Space);
        let descend_held = keys.pressed(KeyCode::ControlLeft);
        let down = |k| keys.pressed(k) as u8 as f32;
        let move_local = Vec3::new(
            down(KeyCode::KeyD) - down(KeyCode::KeyA),
            0.0,
            down(KeyCode::KeyS) - down(KeyCode::KeyW),
        )
        .normalize_or_zero();

        if !self.flying {
            if keys.just_pressed(KeyCode::KeyC) {
                self.crouch_toggle = !self.crouch_toggle;
            }
            if keys.just_pressed(KeyCode::Space) {
                self.jump_buffer = JUMP_BUFFER_TIME;
                self.crouch_toggle = false;
            }
            if sprint_held && move_local.length_squared() > 0.01 && !crouch_held {
                self.crouch_toggle = false;
            }
        }

        self.keys = KeyState {
            walk_held,
            sprint_held,
            crouch_held,
            ascend_held,
            descend_held,
            move_local,
        };
        self.last_cam_xz = cam.translation.xz();
    }

    pub fn motion(&mut self, input: Vec3, speed: f32, dt: f32) -> Vec3 {
        self.control_active = true;
        if self.flying {
            self.input = Vec3::ZERO;
            return Vec3::ZERO;
        }
        let sprinting = self.keys.sprint_held || speed > 8.0;
        let pace = if self.keys.walk_held {
            WALK_SPEED
        } else if self.is_crouching() {
            CROUCH_SPEED
        } else if sprinting {
            SPRINT_SPEED
        } else {
            JOG_SPEED
        };
        let target = input * pace;
        let rate = if !self.grounded {
            6.5
        } else if target.length_squared() < self.input.length_squared() {
            14.0
        } else {
            10.5
        };
        self.input = self.input.lerp(target, 1.0 - (-rate * dt).exp());
        self.input
    }

    pub fn follow(&mut self, cam: &mut Transform, woods: &Woods, dt: f32, tour: bool) {
        if dt <= 0.0 && self.eye.is_some() {
            return;
        }
        if self.stride && self.third && !tour {
            self.stride_time += dt;
            let ramp = super::smoothstep(0.0, 0.45, self.stride_time);
            let target_speed = JOG_SPEED.lerp(SPRINT_SPEED, ramp);
            let step = cam.forward().xz().normalize_or_zero() * target_speed * dt;
            let next = woods.walk(cam.translation.xz(), step);
            cam.translation = Vec3::new(
                next.x,
                terrain_height(next).max(-0.55) + STAND_EYE_HEIGHT,
                next.y,
            );
            self.keys.sprint_held = true;
        }
        self.follow_with_trunks(cam, woods.planting(), dt, tour);
    }

    fn follow_with_trunks(
        &mut self,
        cam: &mut Transform,
        trunks: impl IntoIterator<Item = (Vec3, f32, f32)>,
        dt: f32,
        tour: bool,
    ) {
        if dt <= 0.0 && self.eye.is_some() {
            return;
        }
        let dt_safe = dt.max(0.001);
        let yaw = cam.rotation.to_euler(EulerRot::YXZ).0;

        let teleported = if self.flying {
            self.eye.is_none() || (cam.translation.xz() - self.last_cam_xz).length() > 1.5
        } else {
            let p = cam.translation.xz();
            self.eye.is_none() || (p - self.base.xz()).length() > 2.5
        };

        if self.flying {
            if teleported {
                self.fly_pos = cam.translation;
                self.fly_pos.y = self.fly_pos.y.max(free_fly_floor(self.fly_pos.xz()));
                self.fly_vel = Vec3::ZERO;
                self.facing = Quat::from_rotation_y(yaw + PI);
                self.prev_yaw = yaw + PI;
                self.prev_vel_xz = Vec2::ZERO;
                self.arm = self.third as u8 as f32;
                self.spring = 0.0;
                self.boom_clear = 1.0;
            } else {
                let fly_speed = if self.keys.sprint_held {
                    FLY_TURBO_SPEED
                } else {
                    FLY_SPEED
                };
                let mut wish = Vec3::ZERO;
                if self.control_active {
                    wish += *cam.forward() * (-self.keys.move_local.z);
                    wish += *cam.right() * self.keys.move_local.x;
                    let vert = (self.keys.ascend_held as u8 as f32)
                        - (self.keys.descend_held as u8 as f32);
                    wish += Vec3::Y * vert;
                    if wish.length_squared() > 1.0 {
                        wish = wish.normalize();
                    }
                }
                let target_vel = wish * fly_speed;
                self.fly_vel = self.fly_vel.lerp(target_vel, 1.0 - (-7.5 * dt).exp());
                let delta = self.fly_vel * dt;
                let substeps = (delta.length() / 0.75).ceil().max(1.0) as usize;
                let step = delta / substeps as f32;
                for _ in 0..substeps {
                    self.fly_pos += step;
                    let floor_y = free_fly_floor(self.fly_pos.xz());
                    if self.fly_pos.y < floor_y {
                        self.fly_pos.y = floor_y;
                        self.fly_vel.y = self.fly_vel.y.max(0.0);
                    }
                }
            }
            self.fly_pos.y = self.fly_pos.y.max(free_fly_floor(self.fly_pos.xz()));
            cam.translation = self.fly_pos;
            self.foot_y = self.fly_pos.y - STAND_EYE_HEIGHT;
            self.base = Vec3::new(self.fly_pos.x, self.foot_y, self.fly_pos.z);
            self.velocity = self.fly_vel;
            self.grounded = false;
            self.crouch = 0.0;
        } else {
            let raw_p = cam.translation.xz();
            let prev_p = if teleported { raw_p } else { self.base.xz() };
            let prev_foot = if teleported {
                terrain_height(raw_p).max(-0.55)
            } else {
                self.foot_y
            };
            let (p, boulder_support) =
                resolve_boulder_collision(prev_p, raw_p, prev_foot, &self.boulders);
            cam.translation.x = p.x;
            cam.translation.z = p.y;
            let ground = terrain_height(p)
                .max(-0.55)
                .max(boulder_support.unwrap_or(f32::NEG_INFINITY));
            if teleported {
                self.foot_y = ground;
                self.vel_y = 0.0;
                self.grounded = true;
                self.coyote_timer = COYOTE_TIME;
                self.jump_buffer = 0.0;
                self.landing_squash = 0.0;
                self.base = Vec3::new(p.x, ground, p.y);
                self.velocity = Vec3::ZERO;
                self.facing = Quat::from_rotation_y(yaw + PI);
                self.prev_yaw = yaw + PI;
                self.prev_vel_xz = Vec2::ZERO;
                self.bank = 0.0;
                self.accel_lean = 0.0;
                self.arm = self.third as u8 as f32;
                self.spring = 0.0;
                self.boom_clear = 1.0;
            } else {
                self.jump_buffer = (self.jump_buffer - dt).max(0.0);
                if self.grounded {
                    self.coyote_timer = COYOTE_TIME;
                } else {
                    self.coyote_timer = (self.coyote_timer - dt).max(0.0);
                }

                if self.jump_buffer > 0.0 && (self.grounded || self.coyote_timer > 0.0) {
                    self.vel_y = JUMP_VELOCITY;
                    self.grounded = false;
                    self.coyote_timer = 0.0;
                    self.jump_buffer = 0.0;
                    self.landing_squash = 0.0;
                }

                if self.grounded {
                    if self.foot_y - ground > 0.35 {
                        self.grounded = false;
                    } else {
                        self.foot_y = ground;
                        self.vel_y = 0.0;
                    }
                }
                if !self.grounded {
                    self.vel_y -= GRAVITY * dt;
                    self.foot_y += self.vel_y * dt;
                    if self.foot_y <= ground && self.vel_y <= 0.0 {
                        let impact = (-self.vel_y / 9.5).clamp(0.22, 1.0);
                        self.landing_squash = impact;
                        self.landing_burst = true;
                        self.foot_y = ground;
                        self.vel_y = 0.0;
                        self.grounded = true;
                    }
                }

                let want_crouch = (self.is_crouching() && self.grounded) as u8 as f32;
                self.crouch += (want_crouch - self.crouch) * (1.0 - (-12.0 * dt).exp());
                self.landing_squash *= (-11.0 * dt).exp();
                if self.landing_squash < 0.002 {
                    self.landing_squash = 0.0;
                }

                let base = Vec3::new(p.x, self.foot_y, p.y);
                let step = base - self.base;
                self.velocity = self.velocity.lerp(step / dt_safe, 1.0 - (-16.0 * dt).exp());
                self.base = base;
            }

            let eye_h = STAND_EYE_HEIGHT - CROUCH_DROP * self.crouch - 0.14 * self.landing_squash;
            cam.translation.y = self.foot_y + eye_h;
        }

        self.eye = (!tour).then_some(*cam);

        let horiz_vel = self.velocity.xz();
        let horiz_speed = horiz_vel.length();
        if horiz_speed > 0.14 {
            let heading = horiz_vel.x.atan2(horiz_vel.y);
            let turn_rate = if self.flying { 8.0 } else { 13.0 };
            self.facing = self.facing.slerp(
                Quat::from_rotation_y(heading),
                1.0 - (-turn_rate * dt).exp(),
            );
        } else if self.flying {
            self.facing = self
                .facing
                .slerp(Quat::from_rotation_y(yaw + PI), 1.0 - (-6.0 * dt).exp());
        }

        // Smooth banking into turns and forward/back acceleration lean
        let cur_yaw = self.facing.to_euler(EulerRot::YXZ).0;
        let mut dyaw = cur_yaw - self.prev_yaw;
        while dyaw > PI {
            dyaw -= 2.0 * PI;
        }
        while dyaw < -PI {
            dyaw += 2.0 * PI;
        }
        let yaw_rate = (dyaw / dt_safe).clamp(-6.0, 6.0);
        let speed_norm = (horiz_speed / SPRINT_SPEED).clamp(0.0, 1.2);
        let bank_limit = if self.flying { 0.30 } else { 0.16 };
        let target_bank = (-yaw_rate * 0.055 * speed_norm).clamp(-bank_limit, bank_limit);
        self.bank += (target_bank - self.bank) * (1.0 - (-9.0 * dt).exp());

        let forward_xz = (self.facing * Vec3::Z).xz().normalize_or_zero();
        let accel_fwd = ((horiz_vel - self.prev_vel_xz) / dt_safe).dot(forward_xz);
        let target_accel_lean = (accel_fwd * 0.0085).clamp(-0.09, 0.11);
        self.accel_lean += (target_accel_lean - self.accel_lean) * (1.0 - (-8.0 * dt).exp());
        self.prev_vel_xz = horiz_vel;
        self.prev_yaw = cur_yaw;

        // Smooth head look toward camera direction (fades gently when orbiting to view front)
        let look_local = self.facing.inverse() * *cam.forward();
        let front_fade = super::smoothstep(-0.30, 0.25, look_local.z);
        let target_hy = look_local
            .x
            .atan2(look_local.z.abs().max(0.15))
            .clamp(-0.68, 0.68)
            * front_fade;
        let target_hp = look_local.y.clamp(-0.42, 0.42) * front_fade;
        self.head_yaw += (target_hy - self.head_yaw) * (1.0 - (-9.5 * dt).exp());
        self.head_pitch += (target_hp - self.head_pitch) * (1.0 - (-9.5 * dt).exp());

        // Per-state SmoothCam framing profile
        let stance = if self.flying {
            MoveStance::FreeFly
        } else if self.crouch > 0.35 {
            MoveStance::Crouch
        } else if horiz_speed > 7.6 || (self.keys.sprint_held && horiz_speed > 4.2) {
            MoveStance::Sprint
        } else if horiz_speed > 3.6 {
            MoveStance::Jog
        } else if horiz_speed > 0.35 {
            MoveStance::Walk
        } else {
            MoveStance::Idle
        };
        let mut profile = stance.camera_profile();
        if self.flying && self.keys.sprint_held && self.velocity.length() > 14.0 {
            profile.fov_delta = 8.0;
            profile.back = 4.65;
        }

        // Dedicated smooth FOV delta (layered over MenuState::settings.fov_degrees())
        let target_fov_delta = if self.third {
            profile.fov_delta
        } else if self.flying && self.keys.sprint_held && self.velocity.length() > 14.0 {
            7.0
        } else if stance == MoveStance::Sprint {
            5.0
        } else if stance == MoveStance::Crouch {
            -2.5
        } else {
            0.0
        };
        if teleported {
            self.cam_fov.reset(target_fov_delta);
        } else {
            self.cam_fov.step(target_fov_delta, 5.5, dt);
        }

        // Exact critically damped 1P <-> 3P boom arm blend
        let target_arm = self.third as u8 as f32;
        let err = self.arm - target_arm;
        let b = self.spring + 11.0 * err;
        let decay = (-11.0 * dt).exp();
        self.arm = target_arm + (err + b * dt) * decay;
        self.spring = (self.spring - b * 11.0 * dt) * decay;

        let ground_y = self.support_ground_y(self.base.xz());
        let air_y = (self.base.y - ground_y).max(0.0);
        if teleported {
            self.cam_xz.reset(self.base.xz());
            self.cam_ground_y.reset(ground_y);
            self.cam_air_y.reset(air_y);
            self.cam_right.reset(profile.right);
            self.cam_back.reset(profile.back);
            self.cam_pivot_y.reset(profile.pivot_y);
            self.boom_clear = 1.0;
        } else {
            // Channel 1: Separated XZ world-space spring-damper with velocity compensation
            // Keeps organic trailing on sudden bursts/turns while bounding steady sprint lag (~0.35m).
            let omega_xz = if self.flying { 14.0 } else { 12.0 };
            let lead_xz = self.base.xz() + self.velocity.xz() * (1.56 / omega_xz);
            self.cam_xz.step(lead_xz, omega_xz, dt);
            let max_lag = if self.flying { 1.15 } else { 0.62 };
            let lag = self.cam_xz.value - self.base.xz();
            if lag.length() > max_lag {
                self.cam_xz.value = self.base.xz() + lag.normalize() * max_lag;
            }

            // Channel 2: Separated vertical spring-damper
            // Low-pass ground filter (omega = 4.8) eliminates hilly terrain micro-jitter!
            self.cam_ground_y.step(ground_y, 4.8, dt);
            self.cam_air_y.step(air_y, 10.5, dt);

            // Channel 3: Smooth per-state shoulder offset transitions
            self.cam_right.step(profile.right, 5.8, dt);
            self.cam_back.step(profile.back, 5.6, dt);
            self.cam_pivot_y.step(profile.pivot_y, 7.2, dt);
        }

        if self.arm < 0.001 {
            return;
        }

        let mut smooth_base_y = self.cam_ground_y.value + self.cam_air_y.value;
        if !self.flying {
            smooth_base_y = smooth_base_y.clamp(self.base.y - 0.85, self.base.y + 0.85);
        }

        let pivot = Vec3::new(
            self.cam_xz.value.x,
            smooth_base_y + self.cam_pivot_y.value - 0.10 * self.landing_squash,
            self.cam_xz.value.y,
        );
        let desired_end =
            pivot + *cam.back() * self.cam_back.value + *cam.right() * self.cam_right.value;

        let mut hit_frac = clear_boom_frac(pivot, desired_end);
        if !self.flying {
            let ray = (desired_end - pivot).xz();
            let ray_len2 = ray.length_squared().max(0.001);
            for (root, size, breadth) in trunks {
                if root.xz().distance_squared(self.base.xz()) > 18.0 {
                    continue;
                }
                let t = ((root.xz() - pivot.xz()).dot(ray) / ray_len2).clamp(0.0, 1.0);
                if (pivot.xz() + ray * t).distance(root.xz()) < 0.24 + size * breadth * 0.09 {
                    hit_frac = hit_frac.min((t - 0.18).max(0.14));
                }
            }
        }
        // Smooth distance clamping: fast retract into clearance, gentle release when clear
        let clamp_rate = if hit_frac < self.boom_clear {
            22.0
        } else {
            5.0
        };
        if teleported {
            self.boom_clear = hit_frac;
        } else {
            self.boom_clear += (hit_frac - self.boom_clear) * (1.0 - (-clamp_rate * dt).exp());
        }
        let boom = pivot.lerp(desired_end, self.boom_clear);
        cam.translation = cam.translation.lerp(boom, self.arm);

        if self.portrait && self.third {
            let target = self.base + Vec3::Y * 1.04;
            let offset = self.facing * Vec3::new(0.92, 0.29, 1.94);
            *cam = Transform::from_translation(target + offset).looking_at(target, Vec3::Y);
        }

        // Prefer staying above water surface during normal shallow wading unless diving/looking down
        let pitch = cam.rotation.to_euler(EulerRot::YXZ).1;
        let water_keep = (!self.flying as u8 as f32)
            * super::smoothstep(-0.62, -0.32, pitch)
            * super::smoothstep(-0.55, -0.25, self.base.y);
        if water_keep > 0.01 {
            let water_floor = WATER_Y + 0.35;
            if cam.translation.y < water_floor {
                cam.translation.y = cam.translation.y.lerp(water_floor, water_keep);
            }
        }

        cam.translation.y = cam
            .translation
            .y
            .max(camera_terrain_floor(cam.translation.xz()));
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
        self.input = Vec3::ZERO;
        self.vel_y = 0.0;
        self.grounded = !self.flying;
        self.landing_squash = 0.0;
        let p = cam.translation.xz();
        let ground = terrain_height(p).max(-0.55);
        self.foot_y = if self.flying {
            cam.translation.y - STAND_EYE_HEIGHT
        } else {
            ground
        };
        self.fly_pos = cam.translation;
        if self.flying {
            self.fly_pos.y = self.fly_pos.y.max(free_fly_floor(self.fly_pos.xz()));
        }
        self.fly_vel = Vec3::ZERO;
        self.base = Vec3::new(p.x, self.foot_y, p.y);
        self.facing = Quat::from_rotation_y(cam.rotation.to_euler(EulerRot::YXZ).0 + PI);
        self.prev_yaw = self.facing.to_euler(EulerRot::YXZ).0;
        self.prev_vel_xz = Vec2::ZERO;
        self.cam_xz.reset(p);
        self.cam_ground_y.reset(ground);
        self.cam_air_y.reset((self.foot_y - ground).max(0.0));
        self.boom_clear = 1.0;
        self.last_cam_xz = p;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TorchMode {
    #[default]
    Auto,
    On,
    Off,
}

fn clear_boom_frac(origin: Vec3, end: Vec3) -> f32 {
    let mut last = 0.0;
    for i in 1..=16 {
        let frac = i as f32 / 16.0;
        let at = origin.lerp(end, frac);
        if at.y < camera_terrain_floor(at.xz()) {
            break;
        }
        last = frac;
    }
    last
}

#[cfg(test)]
fn clear_boom(origin: Vec3, end: Vec3) -> Vec3 {
    origin.lerp(end, clear_boom_frac(origin, end))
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
        self.amount += (self.on as u8 as f32 - self.amount) * (1.0 - (-11.0 * dt).exp());
    }
}

#[derive(Component)]
struct Hiker(bool);
#[derive(Component)]
struct ClothAvatar;
#[derive(Component)]
struct ContactShadow;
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

fn make_contact_shadow_texture(images: &mut Assets<Image>) -> Handle<Image> {
    const N: u32 = 64;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        let v = (y as f32 + 0.5) / N as f32 * 2.0 - 1.0;
        for x in 0..N {
            let u = (x as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let r2 = u * u + v * v;
            let r = r2.sqrt();
            let core = (-r2 * 4.4).exp();
            let rim = 1.0 - super::smoothstep(0.62, 0.98, r);
            let alpha = (0.62 * core * rim).clamp(0.0, 1.0);
            data.extend_from_slice(&[8, 10, 12, (alpha * 255.0).round() as u8]);
        }
    }
    images.add(Image::new(
        Extent3d {
            width: N,
            height: N,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ))
}

#[allow(clippy::too_many_arguments)]
fn spawn(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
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
    let ranger = saved_ranger();
    let path = avatar_path(ranger);
    let (graph, clips) = AnimationGraph::from_clips(
        [0, 1, 2].map(|i| assets.load(GltfAssetLabel::Animation(i).from_asset(path))),
    );
    commands.insert_resource(Gait(graphs.add(graph), clips));
    commands
        .spawn((
            Hiker(ranger),
            SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(path))),
            Visibility::Hidden,
        ))
        .with_child(avatar_hair(ranger, &mut meshes, &mut fabric));

    // Grounded soft contact-shadow disc directly beneath the traveler's feet
    let shadow_tex = make_contact_shadow_texture(&mut images);
    let shadow_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(shadow_tex),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        depth_bias: 2.0,
        ..default()
    });
    commands.spawn((
        ContactShadow,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(1.38, 1.38))),
        MeshMaterial3d(shadow_mat),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
    ));

    for (gear, file) in [
        (Gear::Barrel, "torch.glb#Scene0"),
        (
            Gear::Hand,
            if ranger {
                "grip04.glb#Scene0"
            } else {
                "grip05.glb#Scene0"
            },
        ),
    ] {
        commands.spawn((gear, SceneRoot(assets.load(file)), Visibility::Hidden));
    }
    let color = Color::srgb(1.0, 0.75, 0.49);
    commands.spawn((
        Gear::Spill,
        PointLight {
            color,
            intensity: 0.0,
            range: 4.5,
            radius: 0.09,
            ..default()
        },
    ));
    commands.spawn((
        Gear::Cone,
        SpotLight {
            color,
            intensity: 0.0,
            range: 24.0,
            inner_angle: 0.18,
            outer_angle: 0.51,
            ..default()
        },
    ));
}

/// Surgical pixel re-dye for `Male_Adult_05.glb`'s body atlas (`m009_body`):
/// replaces the bright khaki dad fishing vest & tan sneakers with a weathered
/// dark charcoal-slate expedition tunic, dark trousers, and oiled espresso boots
/// while keeping hand skin completely natural.
fn redye_body_pixel(u: f32, v: f32, rgb: [u8; 3]) -> [u8; 3] {
    let r = rgb[0] as f32 / 255.0;
    let g = rgb[1] as f32 / 255.0;
    let b = rgb[2] as f32 / 255.0;

    // Hands live in the bottom-left and bottom-right corners — keep natural skin!
    let is_hand = v > 0.825 && !(0.225..=0.775).contains(&u);
    if is_hand {
        return rgb;
    }

    let lum = 0.299 * r + 0.587 * g + 0.114 * b;
    let in_boot = (v > 0.752 && (0.205..=0.795).contains(&u))
        || (v > 0.695 && ((0.215..=0.285).contains(&u) || (0.715..=0.785).contains(&u)));
    let in_vest_box = (0.275..=0.725).contains(&u) && v <= 0.752;
    let in_trousers = v < 0.43 && !(0.305..=0.695).contains(&u);

    let (nr, ng, nb) = if in_boot {
        // Boots & soles -> rich dark oiled espresso leather
        let leather = lum.powf(1.12);
        (leather * 0.44, leather * 0.32, leather * 0.24)
    } else if in_trousers && lum < 0.45 {
        // Trousers -> weathered charcoal-slate wool with visible crease shading
        let shade = lum.powf(1.06);
        (shade * 0.58, shade * 0.62, shade * 0.65)
    } else if in_vest_box {
        // Center vest & undershirt region
        let olive_shirt = g >= r * 0.96 && (0.40..=0.60).contains(&u) && v > 0.46;
        if olive_shirt {
            // Undershirt -> deep pine-slate
            (r * 0.58, g * 0.68, b * 0.66)
        } else {
            // Weathered dark slate-teal expedition tunic matching the cloak (readable folds, not crushed black)
            let shade = lum.powf(1.10);
            (shade * 0.31, shade * 0.39, shade * 0.38)
        }
    } else if v < 0.43 {
        let shade = lum.powf(1.06);
        (shade * 0.58, shade * 0.62, shade * 0.65)
    } else {
        // Sleeves -> weathered forest-slate tunic sleeves
        (r * 0.56, g * 0.66, b * 0.70)
    };

    [
        (nr.clamp(0.0, 1.0) * 255.0).round() as u8,
        (ng.clamp(0.0, 1.0) * 255.0).round() as u8,
        (nb.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

/// Surgical pixel re-dye for `Male_Adult_05.glb`'s head atlas (`m009_head`):
/// darkens the grey-white frosted dad beard and silver temple strands into rich
/// dark espresso-umber matching the traveler's dark hair locks, while leaving warm
/// facial skin, lips, eyes, and teeth untouched.
fn redye_head_pixel(u: f32, v: f32, rgb: [u8; 3]) -> [u8; 3] {
    if v >= 0.595 {
        return rgb;
    }
    // Protect eyes strictly and keep a soft elliptical guard over the lips
    let in_eyes = (0.375..=0.625).contains(&u) && (0.225..=0.325).contains(&v);
    if in_eyes {
        return rgb;
    }
    let lx = (u - 0.50) / 0.044;
    let ly = (v - 0.404) / 0.013;
    let lip_guard = super::smoothstep(0.65, 1.25, (lx * lx + ly * ly).sqrt());

    let r = rgb[0] as f32 / 255.0;
    let g = rgb[1] as f32 / 255.0;
    let b = rgb[2] as f32 / 255.0;
    let lum = 0.299 * r + 0.587 * g + 0.114 * b;
    let chroma = (r - b) / r.max(0.01);

    // Soft elliptical beard & jaw mask plus temple/nape hairline
    let bx = (u - 0.50) / 0.23;
    let by = (v - 0.455) / 0.135;
    let beard_mask = (1.0 - super::smoothstep(0.72, 1.15, (bx * bx + by * by).sqrt())) * lip_guard;
    let temple_mask = if v < 0.435 && !(0.34..=0.66).contains(&u) {
        1.0
    } else {
        0.0
    };
    let region = beard_mask.max(temple_mask);
    if region <= 0.001 {
        return rgb;
    }

    // Warm facial skin has high red-blue chroma (~0.47-0.53); grey/silver/frosted beard is lower chroma (~0.12-0.42).
    let grey_hair =
        region * super::smoothstep(0.44, 0.26, chroma) * super::smoothstep(0.08, 0.24, lum);
    if grey_hair <= 0.001 {
        return rgb;
    }

    let (tr, tg, tb) = if beard_mask > 0.2 {
        (r * 0.26, g * 0.20, b * 0.16)
    } else {
        (r * 0.30, g * 0.24, b * 0.19)
    };
    let nr = r + (tr - r) * grey_hair;
    let ng = g + (tg - g) * grey_hair;
    let nb = b + (tb - b) * grey_hair;
    [
        (nr.clamp(0.0, 1.0) * 255.0).round() as u8,
        (ng.clamp(0.0, 1.0) * 255.0).round() as u8,
        (nb.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn classify_and_redye_hiker_image(img: &mut Image) -> bool {
    let w = img.texture_descriptor.size.width as usize;
    let h = img.texture_descriptor.size.height as usize;
    if w < 64 || h < 64 {
        return false;
    }
    let Some(data) = img.data.as_mut() else {
        return false;
    };
    let bpp = data.len() / (w * h);
    if bpp != 4 && bpp != 3 {
        return false;
    }

    let sample = |u: f32, v: f32| -> [u8; 3] {
        let x = ((u * w as f32) as usize).min(w - 1);
        let y = ((v * h as f32) as usize).min(h - 1);
        let idx = (y * w + x) * bpp;
        [data[idx], data[idx + 1], data[idx + 2]]
    };

    // Detect body atlas vs head atlas reliably by known UV landmarks:
    // - Body atlas: top-center (0.50, 0.15) is bright khaki vest (~205, 170, 130)
    // - Head atlas: top-center (0.50, 0.04) is black V-notch (0, 0, 0) & face (0.50, 0.25) is warm skin
    let top_mid = sample(0.50, 0.15);
    let notch = sample(0.50, 0.04);
    let face_mid = sample(0.50, 0.30);

    let is_body = notch[0] > 100
        && top_mid[0] > 140
        && top_mid[1] > 110
        && top_mid[2] > 75
        && top_mid[0] > top_mid[2];
    let is_head = !is_body
        && notch[0] < 15
        && notch[1] < 15
        && notch[2] < 15
        && face_mid[0] > 130
        && face_mid[0].saturating_sub(face_mid[2]) > 35;

    if !is_body && !is_head {
        return false;
    }

    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let idx = (y * w + x) * bpp;
            let src = [data[idx], data[idx + 1], data[idx + 2]];
            let dst = if is_body {
                redye_body_pixel(u, v, src)
            } else {
                redye_head_pixel(u, v, src)
            };
            data[idx] = dst[0];
            data[idx + 1] = dst[1];
            data[idx + 2] = dst[2];
        }
    }
    true
}

#[derive(Default)]
struct TravelerStyle {
    hiker_done: bool,
    hand_done: bool,
    ranger: Option<bool>,
    dyed_images: HashSet<AssetId<Image>>,
}

#[allow(clippy::too_many_arguments)]
fn style_traveler(
    mut styled: Local<TravelerStyle>,
    hikers: Query<(Entity, &Hiker)>,
    hands: Query<(Entity, &Gear)>,
    parents: Query<&ChildOf>,
    mat_holders: Query<(Entity, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    if let Ok((_, choice)) = hikers.single()
        && styled.ranger != Some(choice.0)
    {
        styled.ranger = Some(choice.0);
        styled.hiker_done = false;
        styled.hand_done = false;
        styled.dyed_images.clear();
    }
    if !styled.hiker_done
        && let Ok((hiker_root, choice)) = hikers.single()
    {
        let mut found = 0usize;
        let mut ready = 0usize;
        for (entity, mat_handle) in &mat_holders {
            if !parents.iter_ancestors(entity).any(|a| a == hiker_root) {
                continue;
            }
            found += 1;
            let Some(mat) = materials.get_mut(&mat_handle.0) else {
                continue;
            };
            if let Some(tex_handle) = mat.base_color_texture.clone() {
                let id = tex_handle.id();
                let Some(img) = images.get_mut(&tex_handle) else {
                    continue;
                };
                if !styled.dyed_images.contains(&id) {
                    if !choice.0 && classify_and_redye_hiker_image(img) {
                        mat.perceptual_roughness = 0.93;
                        mat.reflectance = 0.10;
                    }
                    styled.dyed_images.insert(id);
                }
                ready += 1;
            } else {
                ready += 1;
            }
        }
        if found > 0 && ready == found {
            styled.hiker_done = true;
        }
    }

    // Restyle 1P torch grip (`grip05.glb`) into a sleek dark charcoal leather glove & sleeve
    // so it never renders as a bright orange Play-Doh forearm at night.
    if !styled.hand_done {
        for (hand_root, piece) in &hands {
            if *piece != Gear::Hand {
                continue;
            }
            let mut found = 0usize;
            let mut ready = 0usize;
            for (entity, mat_handle) in &mat_holders {
                if !parents.iter_ancestors(entity).any(|a| a == hand_root) {
                    continue;
                }
                found += 1;
                if let Some(mat) = materials.get_mut(&mat_handle.0) {
                    mat.base_color = Color::srgb(0.11, 0.13, 0.14);
                    mat.base_color_texture = None;
                    mat.perceptual_roughness = 0.92;
                    mat.reflectance = 0.06;
                    mat.metallic = 0.0;
                    ready += 1;
                }
            }
            if found > 0 && ready == found {
                styled.hand_done = true;
            }
        }
    }
}

fn camera_fov(
    menu: Res<super::menu::MenuState>,
    view: Res<View>,
    mut proj: Single<&mut Projection, With<DownsCamera>>,
) {
    if let Projection::Perspective(ref mut p) = **proj {
        let base_deg = menu.settings.fov_degrees();
        let target = (base_deg + view.cam_fov.value)
            .clamp(48.0, 98.0)
            .to_radians();
        if (p.fov - target).abs() > 1e-5 {
            p.fov = target;
        }
    }
}

fn weights(speed: f32) -> [f32; 3] {
    let walk = super::smoothstep(0.02, 1.32, speed);
    let run = super::smoothstep(1.76, 4.03, speed);
    [1.0 - walk, walk - run, run]
}

#[allow(clippy::too_many_arguments)]
fn locomotion(
    mut commands: Commands,
    view: Res<View>,
    state: Res<SceneState>,
    gait: Option<Res<Gait>>,
    cam: Single<&Transform, (With<DownsCamera>, Without<Hiker>, Without<ContactShadow>)>,
    mut model: Query<
        (Entity, &mut Transform, &mut Visibility),
        (With<Hiker>, Without<ContactShadow>),
    >,
    mut shadow: Query<
        (
            &mut Transform,
            &mut Visibility,
            &MeshMaterial3d<StandardMaterial>,
        ),
        (With<ContactShadow>, Without<Hiker>),
    >,
    mut materials: ResMut<Assets<StandardMaterial>>,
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

    let horiz_speed = view.velocity.xz().length();
    let forward = view.facing * Vec3::Z;
    let p = view.base.xz();
    let ground_y = view.support_ground_y(p);
    let air_h = (view.base.y - ground_y).max(0.0);

    let slope = if view.grounded && !view.flying {
        terrain_height(p + forward.xz() * 0.5) - terrain_height(p - forward.xz() * 0.5)
    } else {
        0.0
    };
    let sprint_lean = super::smoothstep(5.5, SPRINT_SPEED, horiz_speed) * 0.08;
    let fly_lean = if view.flying {
        (view.velocity.length() / 22.0).clamp(0.0, 1.0) * 0.30
    } else {
        0.0
    };
    let lean = (horiz_speed * 0.011 + sprint_lean + fly_lean + view.accel_lean
        - slope.atan() * 0.26)
        .clamp(-0.16, 0.34);

    tr.translation = view.base;
    tr.rotation =
        view.facing * Quat::from_rotation_x(lean) * Quat::from_rotation_z(view.bank * 0.65);
    // Keep pelvis centered over the footprint when leaning forward
    tr.translation.z -= forward.z * lean.sin() * 0.85;
    tr.translation.x -= forward.x * lean.sin() * 0.85;

    // Fade against the receiver so jumping above water cannot reveal a submerged disc.
    if let Ok((mut s_tf, mut s_vis, s_mat_handle)) = shadow.single_mut() {
        let day = state.time_of_day().day;
        let fade = contact_shadow_alpha(ground_y, air_h, day, view.flying);
        let show_shadow = show && air_h < 4.8 && fade > 0.001;
        *s_vis = if show_shadow {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if show_shadow {
            let eps = 0.28;
            let hx =
                terrain_height(p + Vec2::new(eps, 0.0)) - terrain_height(p - Vec2::new(eps, 0.0));
            let hz =
                terrain_height(p + Vec2::new(0.0, eps)) - terrain_height(p - Vec2::new(0.0, eps));
            let normal = Vec3::new(-hx, 2.0 * eps, -hz).normalize_or_zero();
            let align =
                Quat::from_rotation_arc(Vec3::Y, if normal.y > 0.1 { normal } else { Vec3::Y });
            s_tf.translation = Vec3::new(p.x, ground_y + 0.028, p.y);
            s_tf.rotation = align;
            let scale = 1.0 + air_h * 0.24 + view.crouch * 0.14 + view.landing_squash * 0.10;
            s_tf.scale = Vec3::splat(scale);
            if let Some(mat) = materials.get_mut(&s_mat_handle.0) {
                mat.base_color = Color::srgba(1.0, 1.0, 1.0, fade);
            }
        }
    }

    for (entity, mut player, graph) in &mut players {
        if !parents.iter_ancestors(entity).any(|e| e == root) {
            continue;
        }
        if graph.is_none() {
            commands
                .entity(entity)
                .insert(AnimationGraphHandle(gait.0.clone()));
        }
        let blend = if view.flying {
            let fly_w = (view.velocity.length() / 16.0).clamp(0.0, 0.25);
            [1.0 - fly_w, 0.0, fly_w]
        } else {
            weights(horiz_speed)
        };
        let walk_rate = (horiz_speed / 1.85).clamp(0.65, 1.55);
        let run_rate = (horiz_speed / 4.35).clamp(0.82, 2.15);
        let air_scale = if view.flying {
            0.35
        } else if !view.grounded {
            0.28
        } else {
            1.0
        };
        let speeds = [1.0, walk_rate * air_scale, run_rate * air_scale];
        for (i, node) in gait.1.iter().enumerate() {
            player
                .play(*node)
                .repeat()
                .set_weight(blend[i])
                .set_speed(speeds[i]);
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
    let gold = (1.0 - super::smoothstep(0.08, 0.39, tod.light_dir.y)) * tod.day;
    tr.look_to(-tod.light_dir, Vec3::Y);
    light.color = Color::linear_rgb(
        0.39 + 0.61 * tod.day,
        0.59 + 0.35 * tod.day - 0.46 * gold,
        1.0 - 0.18 * tod.day - 0.58 * gold,
    );
    light.illuminance = (870.0 + tod.day * 13200.0) * (1.0 - weather.overcast * 0.76);
    ambient.color = Color::linear_rgb(
        0.39 + 0.55 * tod.day,
        0.60 + 0.38 * tod.day - 0.16 * gold,
        1.0 - 0.29 * gold,
    );
    ambient.brightness = 820.0 + tod.day * (1320.0 - 560.0 * weather.overcast);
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

fn rotate_bone_world(
    bone_entity: Entity,
    delta_world: Quat,
    parents: &Query<&ChildOf>,
    local: &mut Query<&mut Transform>,
) {
    let joint = world(bone_entity, parents, local);
    let mut bone = local.get_mut(bone_entity).unwrap();
    let desired = bone.rotation * joint.rotation.inverse() * delta_world * joint.rotation;
    bone.rotation = desired.normalize();
}

fn shift_bone_world(
    bone_entity: Entity,
    offset_world: Vec3,
    parents: &Query<&ChildOf>,
    local: &mut Query<&mut Transform>,
) {
    let Some(parent_e) = parents.get(bone_entity).ok().map(|c| c.parent()) else {
        return;
    };
    let parent_w = world(parent_e, parents, local);
    let local_delta = parent_w
        .to_matrix()
        .inverse()
        .transform_vector3(offset_world);
    if local_delta.is_finite() {
        local.get_mut(bone_entity).unwrap().translation += local_delta;
    }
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
    let along = (upper * upper - lower * lower + d * d) / (2.0 * d);
    let elbow = a
        + dir * along
        + (pole - dir * dir.dot(pole)).normalize_or_zero()
            * (upper * upper - along * along).max(0.0).sqrt();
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
        if self
            .bones
            .get("Neck")
            .is_some_and(|id| !names.contains(*id))
        {
            *self = Self::default();
        }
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
    mut view: ResMut<View>,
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

    // Sleek, tucked lower-right 1P torch placement with gentle stride & breath sway
    let sway_t = time.elapsed_secs();
    let move_amp = (view.velocity.xz().length() / SPRINT_SPEED).clamp(0.0, 1.0);
    let bob_x = (sway_t * (1.3 + move_amp * 5.2)).sin() * (0.003 + move_amp * 0.010);
    let bob_y = (sway_t * (2.6 + move_amp * 10.4)).cos() * (0.0025 + move_amp * 0.009);
    let mut lamp = Transform::from_translation(
        cam.translation + *cam.forward() * 0.44 + *cam.right() * (0.28 + bob_x)
            - *cam.up() * (0.27 - bob_y),
    )
    .looking_at(cam.translation + *cam.forward() * 14.0, *cam.up());

    // Strong grass trample burst on jump touchdown (works in both 1P and 3P)
    if view.landing_burst {
        view.landing_burst = false;
        let center = view.base.xz();
        let forward_xz = (view.facing * Vec3::Z).xz().normalize_or_zero();
        let right_xz = Vec2::new(-forward_xz.y, forward_xz.x);
        for offset in [Vec2::ZERO, right_xz * 0.32, -right_xz * 0.32] {
            let i = state.trail_idx;
            let p = center + offset;
            state.last_step = p;
            state.trail[i] = Vec4::new(p.x, p.y, 1.35, 0.0);
            state.trail_idx = (i + 1) % 4;
        }
    }

    let w = view.torch.amount;
    if visible {
        let bones = &rig.bones;
        let model = *transforms.get(root).unwrap();
        let forward = (view.facing * Vec3::Z).normalize_or_zero();
        let right = (view.facing * Vec3::NEG_X).normalize_or_zero();
        let left = -right;
        let horiz_speed = view.velocity.xz().length();

        // 1. Pelvis drop for crouch & landing knee-absorb squash
        let pelvis_drop = view.crouch * 0.38 + view.landing_squash * 0.16;
        if pelvis_drop > 0.001
            && let Some(&pelvis) = bones.get("Pelvis")
        {
            shift_bone_world(pelvis, -Vec3::Y * pelvis_drop, &parents, &mut transforms);
        }

        // 2. Full-body adaptive procedural torso/spine/head overlay
        let sprint_f = super::smoothstep(5.8, SPRINT_SPEED, horiz_speed);
        let spine_pitch = view.crouch * 0.34
            + sprint_f * 0.14
            + view.landing_squash * 0.18
            + if !view.grounded && !view.flying {
                0.10 + (-view.vel_y * 0.015).clamp(-0.08, 0.14)
            } else {
                0.0
            };
        let spine_bank = view.bank * 0.75;

        for (bone_name, pitch_w, bank_w) in [
            ("Spine", 0.30, 0.35),
            ("Spine1", 0.38, 0.35),
            ("Spine2", 0.32, 0.30),
        ] {
            if let Some(&e) = bones.get(bone_name) {
                let d_pitch = Quat::from_axis_angle(left, spine_pitch * pitch_w);
                let d_bank = Quat::from_axis_angle(forward, spine_bank * bank_w);
                rotate_bone_world(e, d_pitch * d_bank, &parents, &mut transforms);
            }
        }

        // Counter-pitch neck/head so eyes stay level on the horizon + look toward camera direction
        let counter_pitch = -spine_pitch * 0.68;
        for (bone_name, w_share) in [("Neck", 0.38), ("Head", 0.62)] {
            if let Some(&e) = bones.get(bone_name) {
                let d_yaw = Quat::from_axis_angle(Vec3::Y, view.head_yaw * w_share);
                let d_pitch =
                    Quat::from_axis_angle(left, (counter_pitch - view.head_pitch) * w_share);
                rotate_bone_world(e, d_yaw * d_pitch, &parents, &mut transforms);
            }
        }

        // 3. Legs: grounded terrain IK (with crouch knee bend) vs airborne jump/fly pose
        let mut contact = None;
        if view.grounded && !view.flying {
            for (side_idx, side) in [
                ["L Thigh", "L Calf", "L Foot"],
                ["R Thigh", "R Calf", "R Foot"],
            ]
            .iter()
            .enumerate()
            {
                let chain = side.map(|name| bones[name]);
                let foot = world(chain[2], &parents, &transforms).translation;
                let restored_y = foot.y + pelvis_drop;
                let ground = view.support_ground_y(foot.xz());
                let rise = ground - view.base.y;
                let mut target = Vec3::new(foot.x, restored_y + rise, foot.z);
                target.y = target.y.max(ground + 0.104);
                let ankle = world(chain[2], &parents, &transforms).rotation;
                let side_sign = if side_idx == 0 { -1.0 } else { 1.0 };
                let pole = (forward + right * (side_sign * 0.18 * view.crouch)).normalize_or_zero();
                let ik_weight = super::smoothstep(0.24, 0.10, restored_y - view.base.y)
                    .max(view.crouch)
                    .max(view.landing_squash);
                reach(chain, target, pole, ik_weight, &parents, &mut transforms);
                let parent = world(chain[1], &parents, &transforms).rotation;
                transforms.get_mut(chain[2]).unwrap().rotation = parent.inverse() * ankle;
                if contact.is_none_or(|(_, y)| foot.y < y) {
                    contact = Some((foot.xz(), foot.y));
                }
            }
        } else if view.flying {
            // Subtle aerial glide leg trail
            let trail = (view.velocity.length() / 20.0).clamp(0.15, 0.55);
            for (i, [thigh, calf]) in [["L Thigh", "L Calf"], ["R Thigh", "R Calf"]]
                .iter()
                .enumerate()
            {
                let stagger = if i == 0 { 0.08 } else { -0.06 };
                if let Some(&t_e) = bones.get(*thigh) {
                    rotate_bone_world(
                        t_e,
                        Quat::from_axis_angle(left, 0.22 * trail + stagger),
                        &parents,
                        &mut transforms,
                    );
                }
                if let Some(&c_e) = bones.get(*calf) {
                    rotate_bone_world(
                        c_e,
                        Quat::from_axis_angle(left, 0.30 + 0.18 * trail),
                        &parents,
                        &mut transforms,
                    );
                }
            }
        } else {
            // Athletic jump pose: tucked lead knee on ascent, extended brace on descent
            let rise_t = (view.vel_y / JUMP_VELOCITY).clamp(-1.0, 1.0);
            let tuck = 0.5 + 0.5 * rise_t;
            let l_thigh_ang = -0.52 * tuck - 0.12;
            let r_thigh_ang = 0.18 * tuck - 0.22;
            let l_calf_ang = 0.72 * tuck + 0.22;
            let r_calf_ang = 0.38 * tuck + 0.18;
            for (bone_name, ang) in [
                ("L Thigh", l_thigh_ang),
                ("R Thigh", r_thigh_ang),
                ("L Calf", l_calf_ang),
                ("R Calf", r_calf_ang),
            ] {
                if let Some(&e) = bones.get(bone_name) {
                    rotate_bone_world(
                        e,
                        Quat::from_axis_angle(left, ang),
                        &parents,
                        &mut transforms,
                    );
                }
            }
        }

        if let Some((p, _)) = contact
            && horiz_speed > 0.22
            && p.distance(state.last_step) > 0.48
        {
            let i = state.trail_idx;
            state.last_step = p;
            state.trail[i] = Vec4::new(p.x, p.y, 1.0, 0.0);
            state.trail_idx = (i + 1) % 4;
        }

        if w > 0.005 {
            let chain = ["R UpperArm", "R Forearm", "R Hand"].map(|name| bones[name]);
            let shoulder = world(chain[0], &parents, &transforms).translation;
            let look = view.facing.inverse() * *cam.forward();
            let yaw = look.x.atan2(look.z).clamp(-0.83, 0.83);
            let pitch = (look.y - 0.14).clamp(-0.6, 0.6).asin();
            let aim = view.facing * Quat::from_euler(EulerRot::YXZ, yaw, -pitch, 0.0) * Vec3::Z;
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
            lamp.translation = wrist.transform_point(Vec3::new(8.2, 3.45, 0.0));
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
    let power = w * (1.0 + 0.025 * (t * 15.1).sin() + 0.013 * (t * 23.7).sin());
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
            Gear::Hand => {
                // Keep the dark gloved grip neatly tucked in the lower-right corner
                tf.translation -= *lamp.up() * 0.035 + *lamp.forward() * 0.025;
                tf.rotate_local_z(-0.15);
            }
            Gear::Barrel => tf.rotate_local_y(PI),
            Gear::Cone => {
                tf.translation = lens;
                spot.unwrap().intensity = power * 110000.0;
            }
            Gear::Spill => {
                // Keep warm spill slightly forward of the 1P grip so the glove stays grounded
                tf.translation += *lamp.forward() * 0.14 + *lamp.right() * 0.12 + *lamp.up() * 0.05;
                point.unwrap().intensity = power * 5000.0;
            }
        }
    }

    let tod = state.time_of_day();
    let ground_y = view.support_ground_y(view.base.xz());
    let air_h = (view.base.y - ground_y).max(0.0);
    let shadow_w = if visible && !view.flying {
        (1.0 - air_h * 0.25).clamp(0.0, 1.0) * water_shadow_fade(view.base.y)
    } else {
        0.0
    };
    let (proj, ref mut mat) = *pool;
    mat.world_from_clip = cam.to_matrix() * proj.get_clip_from_view().inverse();
    mat.sun = tod.light_dir.extend(tod.day);
    mat.walker = Vec3::new(view.base.x, ground_y, view.base.z).extend(shadow_w);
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
const STEP: f32 = 1.0 / 90.0;
impl Cloth {
    fn tailored(ranger: bool) -> (Self, Mesh) {
        let mut cloth = Self::default();
        let mut indices = Vec::new();
        let mut uv = Vec::new();
        let mut colors = Vec::new();
        let mut data: &[u8] = if ranger {
            include_bytes!("../../assets/downs_ranger.bin")
        } else {
            include_bytes!("../../assets/downs_tailoring.bin")
        };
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
                        _ => super::smoothstep(0.23, 1.0, t),
                    };
                    let k = cloth.particles.len();
                    cloth.particles.push(Particle {
                        rest,
                        p: rest,
                        old: rest,
                        kind,
                        loose,
                    });
                    uv.push([kind as f32 * 2.0 + u, t]);
                    colors.push([shade, shade, shade, 1.0]);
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

    fn step(&mut self, fit: &Fit, wind: Vec3, speed: f32, vel_y: f32, time: f32) {
        let scalp = Capsule(
            fit.head + Vec3::Y * 0.062,
            fit.head + Vec3::Y * 0.132,
            0.093,
        );
        // Heroic streaming aero curve: billows strongly at 11.2 m/s sprint while gravity keeps
        // the cloak sweeping cleanly behind the back & calves instead of flipping over the shoulders.
        let aero = (speed * 0.68).min(5.6);
        let vert_draft = (-vel_y * 0.95).clamp(-4.2, 4.8);
        for v in &mut self.particles {
            let hair = v.kind == 3;
            let goal = if hair {
                fit.head + fit.gaze * v.rest
            } else {
                fit.neck + fit.shoulders * v.rest
            };
            if !self.initialized || v.loose == 0.0 {
                v.p = goal;
                v.old = goal;
                continue;
            }
            let freq = 5.7 + aero * 0.45;
            let flutter = (v.rest.x * 12.0 + v.rest.y * 6.0 + time * freq).sin();
            let air = wind * (3.8 + flutter * 1.15)
                + Vec3::new(
                    flutter * aero * 0.22,
                    aero * 0.48 - 2.85 + vert_draft,
                    -aero * 2.65,
                );
            let (stiffness, drag) = match v.kind {
                0 => (21.0 + 180.0 * (1.0 - v.loose).powi(3), 0.94),
                1 | 4 => (480.0, 0.85),
                2 => (820.0, 0.81),
                _ => (410.0, 0.91),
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
                if total == 0.0 {
                    continue;
                }
                let delta = b.p - a.p;
                let correction =
                    delta * ((1.0 - rest / delta.length().max(0.00001)) * 0.82 / total);
                let (wa, wb) = (a.loose, b.loose);
                self.particles[i].p += correction * wa;
                self.particles[j].p -= correction * wb;
            }
            for v in &mut self.particles {
                if v.loose == 0.0 {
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
                        let hip = 1.0 - super::smoothstep(0.12, 0.38, (waist.y - v.p.y).abs());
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
            Vec2::new(c.red, c.green) * (1.0 + c.blue * 0.35)
        })
        .unwrap_or(wind.main_dir * wind.strength)
        * weather.wind_boost();
    let air = view.facing.inverse() * Vec3::new(flow.x, 0.0, flow.y);
    let cloth_speed = if view.flying {
        view.velocity.length().min(16.0)
    } else {
        view.velocity.xz().length().min(12.0)
    };
    cloth.accumulator += time.delta_secs().min(0.067);
    while cloth.accumulator >= STEP || !cloth.initialized {
        cloth.step(&fit, air, cloth_speed, view.velocity.y, wind.time);
        cloth.accumulator = (cloth.accumulator - STEP).max(0.0);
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

    fn test_view(third: bool) -> View {
        View {
            third,
            grounded: true,
            boom_clear: 1.0,
            ..default()
        }
    }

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
    fn both_travelers_have_only_hair_and_pinned_roots() {
        let fit = Fit {
            neck: Vec3::Y * 1.52,
            head: Vec3::Y * 1.59,
            body: [Capsule(Vec3::Y * 0.9, Vec3::Y * 1.34, 0.18); 8],
            ..default()
        };
        for ranger in [false, true] {
            let sample = |flow| {
                let (mut cloth, _) = Cloth::tailored(ranger);
                for i in 0..75 {
                    cloth.step(&fit, flow, 0.0, 0.0, i as f32 * STEP);
                }
                let mut sum = Vec3::ZERO;
                let mut tips = 0;
                for p in &cloth.particles {
                    assert_eq!(p.kind, 3, "unexpected garment geometry");
                    assert!(p.p.is_finite());
                    if p.loose == 0.0 {
                        assert!(p.p.distance(fit.head + p.rest) < 0.00001);
                    }
                    if p.loose > 0.95 {
                        sum += p.p;
                        tips += 1;
                    }
                }
                assert!(tips > 0);
                sum / tips as f32
            };
            assert!(sample(Vec3::X * 1.8).x - sample(Vec3::ZERO).x > 0.001);
        }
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

    #[test]
    fn athletic_speeds_fast_sprint_crouch_and_walk() {
        let dt = 1.0 / 60.0;
        let settle = |setup_keys: fn(&mut ButtonInput<KeyCode>), raw_speed: f32| -> f32 {
            let mut view = test_view(true);
            let mut cam = super::super::overlook_view();
            let mut keys = ButtonInput::<KeyCode>::default();
            setup_keys(&mut keys);
            let mut speed = 0.0;
            for _ in 0..90 {
                view.begin(&keys, &mut cam, false);
                speed = view.motion(Vec3::NEG_Z, raw_speed, dt).length();
                keys.clear_just_pressed(KeyCode::KeyC);
            }
            speed
        };

        let walk = settle(|k| k.press(KeyCode::AltLeft), 5.8);
        let crouch = settle(|k| k.press(KeyCode::ControlLeft), 5.8);
        let crouch_toggle = settle(|k| k.press(KeyCode::KeyC), 5.8);
        let jog = settle(|_| {}, 5.8);
        let sprint = settle(|k| k.press(KeyCode::ShiftLeft), 16.0);

        assert!(
            sprint >= 10.0 && (sprint - SPRINT_SPEED).abs() < 0.2,
            "sprint={sprint}"
        );
        assert!((jog - JOG_SPEED).abs() < 0.2, "jog={jog}");
        assert!(
            crouch < jog && (crouch - CROUCH_SPEED).abs() < 0.2,
            "crouch={crouch}"
        );
        assert!(
            (crouch_toggle - CROUCH_SPEED).abs() < 0.2,
            "crouch_toggle={crouch_toggle}"
        );
        assert!(
            walk < crouch && (walk - WALK_SPEED).abs() < 0.2,
            "walk={walk}"
        );
    }

    #[test]
    fn jump_arc_lifts_and_lands_cleanly() {
        let dt = 1.0 / 60.0;
        let mut view = test_view(true);
        let mut cam = super::super::overlook_view();
        let start_xz = cam.translation.xz();
        let ground = terrain_height(start_xz).max(-0.55);
        let mut keys = ButtonInput::<KeyCode>::default();

        // Settle one grounded frame
        view.begin(&keys, &mut cam, false);
        view.follow_with_trunks(&mut cam, std::iter::empty(), dt, false);
        assert!(view.grounded);

        // Press Space to jump
        keys.press(KeyCode::Space);
        view.begin(&keys, &mut cam, false);
        view.follow_with_trunks(&mut cam, std::iter::empty(), dt, false);
        keys.release(KeyCode::Space);
        keys.clear();

        let mut max_lift = 0.0f32;
        let mut saw_airborne = false;
        let mut saw_land_burst = false;
        for _ in 0..90 {
            view.begin(&keys, &mut cam, false);
            view.follow_with_trunks(&mut cam, std::iter::empty(), dt, false);
            let lift = view.foot_y - ground;
            max_lift = max_lift.max(lift);
            if !view.grounded {
                saw_airborne = true;
            }
            if view.landing_burst {
                saw_land_burst = true;
            }
        }

        assert!(saw_airborne, "jump should enter airborne state");
        // Analytic apex: v0^2 / (2g) = 6.8^2 / 37.0 ~= 1.25 m
        assert!(
            max_lift > 1.0 && max_lift < 1.5,
            "unexpected jump apex: {max_lift}"
        );
        assert!(view.grounded, "jump should land cleanly on terrain");
        assert!((view.foot_y - ground).abs() < 0.01);
        assert!(
            saw_land_burst,
            "touchdown should trigger grass trample burst"
        );
    }

    #[test]
    fn free_fly_toggles_and_climbs_vertically() {
        let dt = 1.0 / 60.0;
        let mut view = test_view(true);
        let mut cam = super::super::overlook_view();
        let mut keys = ButtonInput::<KeyCode>::default();

        // Grounded first frame
        view.begin(&keys, &mut cam, false);
        view.follow_with_trunks(&mut cam, std::iter::empty(), dt, false);
        let start_y = view.base.y;
        assert!(!view.flying);

        // Toggle free-fly ON with F3
        keys.press(KeyCode::F3);
        view.begin(&keys, &mut cam, false);
        assert!(view.flying);
        keys.clear();

        // Climb vertically with Space + Shift turbo
        keys.press(KeyCode::Space);
        keys.press(KeyCode::ShiftLeft);
        for _ in 0..30 {
            view.begin(&keys, &mut cam, false);
            let ground_motion = view.motion(Vec3::ZERO, 16.0, dt);
            assert_eq!(
                ground_motion,
                Vec3::ZERO,
                "free-fly should bypass woods.walk"
            );
            view.follow_with_trunks(&mut cam, std::iter::empty(), dt, false);
        }
        assert!(
            view.base.y > start_y + 12.0,
            "free-fly Space+Shift should climb rapidly, gained {:.2}m",
            view.base.y - start_y
        );

        // Toggle free-fly OFF with N and verify gentle return to ground physics
        keys.clear();
        keys.press(KeyCode::KeyN);
        view.begin(&keys, &mut cam, false);
        assert!(!view.flying);
        keys.clear();
        for _ in 0..180 {
            view.begin(&keys, &mut cam, false);
            view.follow_with_trunks(&mut cam, std::iter::empty(), dt, false);
        }
        assert!(
            view.grounded,
            "exiting free-fly should land back under gravity"
        );
    }

    #[test]
    fn vertical_camera_filter_damps_sudden_terrain_spikes() {
        // Separated low-pass vertical ground spring must strongly attenuate sudden 1-frame elevation spikes
        let mut filter = Spring1D::default();
        filter.reset(10.0);
        let dt = 1.0 / 60.0;

        // Inject a sharp 1.2m terrain spike for 2 frames then return to baseline
        let after_spike = filter.step(11.2, 4.8, dt);
        let after_spike2 = filter.step(11.2, 4.8, dt);
        let delta = (after_spike2 - 10.0).abs();
        assert!(
            delta < 0.05,
            "sudden terrain spike should be heavily damped to prevent motion sickness, moved {delta:.4}m"
        );
        assert!(after_spike > 10.0 && after_spike < 10.03);

        // Sustained gentle slope should track smoothly without overshoot
        for _ in 0..120 {
            filter.step(12.0, 4.8, dt);
        }
        assert!(
            (filter.value - 12.0).abs() < 0.05,
            "sustained elevation should converge smoothly, got {}",
            filter.value
        );
    }

    #[test]
    fn warm_forehead_is_not_classified_as_a_khaki_vest() {
        let mut img = Image::new_fill(
            bevy::render::render_resource::Extent3d {
                width: 100,
                height: 100,
                depth_or_array_layers: 1,
            },
            bevy::render::render_resource::TextureDimension::D2,
            &[228, 156, 124, 255],
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        );
        img.data.as_mut().unwrap()[1800..1803].fill(0);
        assert!(classify_and_redye_hiker_image(&mut img));
        assert_eq!(&img.data.unwrap()[6200..6203], &[228, 156, 124]);
    }

    #[test]
    fn traveler_redye_replaces_khaki_vest_and_grey_beard_while_preserving_skin() {
        // Khaki dad fishing vest pixel -> dark slate-charcoal expedition tunic
        let vest = redye_body_pixel(0.50, 0.15, [205, 170, 130]);
        assert!(
            vest[0] < 85 && vest[1] < 100 && vest[2] < 100,
            "vest={vest:?}"
        );
        assert!(
            vest[1] >= vest[0],
            "tunic should lean cool slate-teal, not khaki"
        );

        // Tan sneaker pixel -> dark oiled espresso leather boot
        let boot = redye_body_pixel(0.32, 0.88, [160, 132, 95]);
        assert!(
            boot[0] < 85 && boot[1] < 65 && boot[2] < 55,
            "boot={boot:?}"
        );

        // Hand skin pixel -> untouched!
        let hand = redye_body_pixel(0.10, 0.90, [220, 160, 130]);
        assert_eq!(hand, [220, 160, 130]);

        // Grey-white beard pixel -> dark espresso beard
        let beard = redye_head_pixel(0.45, 0.44, [201, 172, 151]);
        assert!(
            beard[0] < 80 && beard[1] < 65 && beard[2] < 55,
            "beard={beard:?}"
        );

        // Warm cheek skin pixel -> untouched!
        let cheek = redye_head_pixel(0.35, 0.36, [206, 133, 104]);
        assert_eq!(cheek, [206, 133, 104]);
    }

    #[test]
    fn player_collides_with_river_stone_boulders_and_can_jump_onto_them() {
        let dt = 1.0 / 60.0;
        let z = -22.0;
        let boulder_pos = Vec2::new(super::super::river_center(z), z);
        let stone = RiverStone { radius: 1.25 };
        let stone_tf = Transform::from_xyz(boulder_pos.x, -0.85, boulder_pos.y)
            .with_scale(Vec3::new(1.9, 1.65, 1.9));
        let collider = BoulderCollider::from_stone(&stone_tf, &stone);
        assert!(collider.top_y > 0.50);

        let mut view = test_view(true);
        view.boulders.push(collider);

        // Start wading in the river 2.2 m away from the boulder and walk straight toward it
        let start = boulder_pos - Vec2::new(2.2, 0.0);
        let mut cam = Transform::from_xyz(
            start.x,
            terrain_height(start).max(-0.55) + STAND_EYE_HEIGHT,
            start.y,
        )
        .looking_at(Vec3::new(boulder_pos.x, 0.2, boulder_pos.y), Vec3::Y);
        let keys = ButtonInput::<KeyCode>::default();

        // Settle initial position
        view.begin(&keys, &mut cam, false);
        view.follow_with_trunks(&mut cam, std::iter::empty(), dt, false);

        // Walk straight into the boulder for 40 frames: player must never penetrate inside radius
        for _ in 0..40 {
            view.begin(&keys, &mut cam, false);
            cam.translation.x += 5.0 * dt;
            view.follow_with_trunks(&mut cam, std::iter::empty(), dt, false);
            let dist = view.base.xz().distance(boulder_pos);
            assert!(
                dist >= collider.radius + PLAYER_RADIUS - 1e-3,
                "player penetrated RiverStone boulder: dist={dist:.3}, min={:.3}",
                collider.radius + PLAYER_RADIUS
            );
        }

        // A long frame must not reset the last substep to the far side.
        let (blocked, _) = resolve_boulder_collision(
            boulder_pos - Vec2::X * 2.2,
            boulder_pos + Vec2::X * 2.2,
            -0.55,
            &[collider],
        );
        assert!(blocked.x <= boulder_pos.x - collider.radius - PLAYER_RADIUS + 1e-4);

        // Glancing step slides smoothly around the rock
        let (slid, _) = resolve_boulder_collision(
            boulder_pos + Vec2::new(-1.8, 0.5),
            boulder_pos + Vec2::new(-0.2, 0.5),
            -0.55,
            &[collider],
        );
        assert!(slid.distance(boulder_pos) >= collider.radius + PLAYER_RADIUS - 1e-4);
        assert!(
            slid.y - boulder_pos.y > 0.55,
            "glancing contact should slide tangentially around boulder"
        );

        // Jumping high enough allows standing on top of the boulder
        let (on_top, support) = resolve_boulder_collision(
            boulder_pos + Vec2::new(-0.9, 0.0),
            boulder_pos,
            collider.top_y + 0.15,
            &[collider],
        );
        assert!((on_top - boulder_pos).length() < 1e-4);
        let sy = support.expect("player jumping onto boulder should receive top surface support");
        assert!(sy > 0.45, "boulder top support height={sy}");
    }

    #[test]
    fn free_fly_clamps_strictly_above_terrain_plus_055() {
        let dt = 1.0 / 60.0;
        let mut view = test_view(true);
        // Steep hillside around the exact playtest coordinates from BUG-03
        let start_xz = Vec2::new(-148.0, -110.0);
        let start_h = terrain_height(start_xz);
        let mut cam = Transform::from_xyz(start_xz.x, start_h + 2.0, start_xz.y).looking_at(
            Vec3::new(start_xz.x + 15.0, start_h - 8.0, start_xz.y - 15.0),
            Vec3::Y,
        );
        let mut keys = ButtonInput::<KeyCode>::default();

        // Settle grounded then enter Free-Fly
        view.begin(&keys, &mut cam, false);
        view.follow_with_trunks(&mut cam, std::iter::empty(), dt, false);
        keys.press(KeyCode::F3);
        view.begin(&keys, &mut cam, false);
        assert!(view.flying);
        keys.clear();

        // Dive downward + turbo-fly forward directly into the hillside for 90 frames
        keys.press(KeyCode::ControlLeft);
        keys.press(KeyCode::KeyW);
        keys.press(KeyCode::ShiftLeft);
        for _ in 0..90 {
            view.begin(&keys, &mut cam, false);
            view.motion(Vec3::ZERO, 16.0, dt);
            view.follow_with_trunks(&mut cam, std::iter::empty(), dt, false);

            let fly_min = terrain_height(view.fly_pos.xz()) + FREE_FLY_MIN_CLEARANCE;
            assert!(
                view.fly_pos.y >= fly_min - 1e-4,
                "free-fly body clipped underground: y={:.3} < terrain+0.55 ({:.3}) at {:?}",
                view.fly_pos.y,
                fly_min,
                view.fly_pos.xz()
            );
            let cam_min = terrain_height(cam.translation.xz()) + CAMERA_BOOM_MIN_CLEARANCE;
            assert!(
                cam.translation.y >= cam_min - 1e-4,
                "3P free-fly camera boom clipped underground: y={:.3} < terrain+0.35 ({:.3}) at {:?}",
                cam.translation.y,
                cam_min,
                cam.translation.xz()
            );
        }
    }

    #[test]
    fn contact_shadow_fades_to_zero_when_wading_in_water() {
        // Wading underwater or right at the waterline (base.y < 0.08) -> strictly 0.0
        for y in [-0.55, -0.25, -0.01, 0.0, 0.05, 0.079] {
            assert_eq!(
                water_shadow_fade(y),
                0.0,
                "water_shadow_fade should be 0.0 when wading at y={y}"
            );
            assert_eq!(
                contact_shadow_alpha(y, 0.0, 1.0, false),
                0.0,
                "contact_shadow_alpha should be 0.0 when wading at y={y}"
            );
        }

        // Smooth transition emerging onto the dry bank
        let bank_mid = water_shadow_fade(0.18);
        assert!(bank_mid > 0.2 && bank_mid < 0.8, "mid bank fade={bank_mid}");

        // Fully visible on dry land (base.y >= 0.28)
        assert!((water_shadow_fade(0.35) - 1.0).abs() < 1e-6);
        assert!(contact_shadow_alpha(0.35, 0.0, 1.0, false) > 0.9);

        // Hidden while flying
        assert_eq!(contact_shadow_alpha(2.0, 0.0, 1.0, true), 0.0);
    }
}
