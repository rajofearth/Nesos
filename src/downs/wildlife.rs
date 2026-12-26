//! Living Sky & Meadow Ambient Wildlife for Rolling Downs:
//! - 3 loose flocks of soaring & wheeling birds (24 birds, 18..55 m altitude) with sculpted
//!   feathered-silhouette wings and vertex-shader 2-joint articulated flapping & thermal gliding.
//! - 32 meadow butterflies & 16 river dragonflies (48 insects total) drifting over wildflower
//!   patches & riverbanks with double-wing flutter, gentle camera avoidance scatter, and
//!   automatic rain tucking when `rain_intensity > 0.25`.

use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use super::{
    DownsCamera, SceneState, river_center, river_half_width, terrain_height,
    weather::WeatherState,
    wind::WindField,
};

pub const MAX_INSTANCES: usize = 48;
pub const BIRD_COUNT: usize = 24;
pub const BUTTERFLY_COUNT: usize = 32;
pub const DRAGONFLY_COUNT: usize = 16;

pub const BIRD_MIN_ALT: f32 = 18.0;
pub const BIRD_MAX_ALT: f32 = 55.0;
pub const RAIN_HIDE_THRESHOLD: f32 = 0.25;

#[derive(ShaderType, Clone, Debug)]
pub struct WildlifeUniforms {
    pub lighting: Vec4,
    pub sky_state: Vec4,
    pub anim: Vec4, // x = time, y = kind (0=bird, 1=butterfly, 2=dragonfly), z = rain, w = overcast
    pub pos_scale: [Vec4; MAX_INSTANCES],
    pub fwd_bank: [Vec4; MAX_INSTANCES],
    pub wing_style: [Vec4; MAX_INSTANCES],
}

impl Default for WildlifeUniforms {
    fn default() -> Self {
        Self {
            lighting: Vec4::new(0.68, 0.57, -0.55, 1.0),
            sky_state: Vec4::new(0.0, 0.0, 0.47, 1.0),
            anim: Vec4::ZERO,
            pos_scale: [Vec4::ZERO; MAX_INSTANCES],
            fwd_bank: [Vec4::new(0.0, 0.0, 1.0, 0.0); MAX_INSTANCES],
            wing_style: [Vec4::ZERO; MAX_INSTANCES],
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct WildlifeMat {
    #[uniform(0)]
    pub uniforms: WildlifeUniforms,
}

impl Material for WildlifeMat {
    fn vertex_shader() -> ShaderRef {
        "downs_wildlife.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "downs_wildlife.wgsl".into()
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

#[derive(Clone, Debug)]
pub struct BirdAgent {
    pub flock_center: Vec2,
    pub orbit_radius: f32,
    pub ellipse_ratio: f32,
    pub orbit_tilt: f32,
    pub angle: f32,
    pub angular_speed: f32,
    pub base_alt: f32,
    pub alt_amp: f32,
    pub alt_phase: f32,
    pub scale: f32,
    pub tint: f32,
    pub flap_phase: f32,
    pub flap_freq: f32,
    pub cycle_timer: f32,
    pub cycle_period: f32,
    pub glide_fraction: f32,
    pub pos: Vec3,
    pub fwd: Vec3,
    pub bank: f32,
    pub flap_amp: f32,
    pub glide: f32,
}

impl BirdAgent {
    pub fn step(&mut self, dt: f32, time: f32, wind_dir: Vec2, wind_strength: f32) {
        self.angle = (self.angle + self.angular_speed * dt).rem_euclid(TAU);

        let ct = self.orbit_tilt.cos();
        let st = self.orbit_tilt.sin();
        let rad_mod = 1.0 + 0.14 * (self.angle * 2.0 + self.alt_phase).sin();
        let lx = self.orbit_radius * rad_mod * self.angle.cos();
        let lz = self.orbit_radius * self.ellipse_ratio * rad_mod * self.angle.sin();

        // Gentle thermal drift along the valley without drifting out of bounds
        let drift = wind_dir * ((time * 0.08 + self.alt_phase).sin() * 6.0 * wind_strength.min(1.5));
        let wx = self.flock_center.x + lx * ct - lz * st + drift.x;
        let wz = self.flock_center.y + lx * st + lz * ct + drift.y;

        let ground = terrain_height(Vec2::new(wx, wz)).max(0.0);
        let raw_alt = self.base_alt + self.alt_amp * (time * 0.24 + self.alt_phase).sin();
        let wy = raw_alt
            .max(ground + 10.0)
            .clamp(BIRD_MIN_ALT, BIRD_MAX_ALT);

        let next_pos = Vec3::new(wx, wy, wz);
        let vel = next_pos - self.pos;
        if vel.length_squared() > 1e-6 {
            let new_fwd = vel.normalize();
            let turn_cross = self.fwd.x * new_fwd.z - self.fwd.z * new_fwd.x;
            let target_bank = (turn_cross * 28.0 + self.angular_speed.signum() * 0.22)
                .clamp(-0.62, 0.62);
            self.bank += (target_bank - self.bank) * (dt * 4.5).min(1.0);
            self.fwd = self.fwd.lerp(new_fwd, (dt * 8.0).min(1.0)).normalize_or_zero();
            if self.fwd.length_squared() < 0.5 {
                self.fwd = new_fwd;
            }
        }
        self.pos = next_pos;

        // Alternate between active flapping bursts and calm soaring glides
        self.cycle_timer = (self.cycle_timer + dt) % self.cycle_period;
        let in_glide = (self.cycle_timer / self.cycle_period) < self.glide_fraction;
        let target_glide = if in_glide { 1.0 } else { 0.0 };
        self.glide += (target_glide - self.glide) * (dt * 2.8).min(1.0);
        self.flap_amp = 1.0 - 0.90 * self.glide;
        self.flap_phase = (self.flap_phase + dt * self.flap_freq * TAU * (0.35 + 0.65 * self.flap_amp))
            .rem_euclid(TAU);
    }
}

#[derive(Clone, Debug)]
pub struct InsectAgent {
    pub home: Vec2,
    pub roam_radius: f32,
    pub pos: Vec3,
    pub vel: Vec3,
    pub fwd: Vec3,
    pub phase: f32,
    pub wander_phase: f32,
    pub wander_speed: f32,
    pub base_height: f32,
    pub scale: f32,
    pub tint: f32,
    pub is_dragonfly: bool,
    pub scatter_boost: f32,
    pub hover_timer: f32,
    pub target_offset: Vec2,
}

impl InsectAgent {
    pub fn step(&mut self, dt: f32, time: f32, cam_pos: Vec3, activity: f32) {
        if self.is_dragonfly {
            // Hover-and-dart rhythm along riverbanks & reeds
            self.hover_timer -= dt;
            if self.hover_timer <= 0.0 {
                self.wander_phase = (self.wander_phase + 2.399_963) % TAU;
                let r = self.roam_radius * (0.35 + 0.65 * ((self.wander_phase * 3.7).sin() * 0.5 + 0.5));
                self.target_offset = Vec2::new(self.wander_phase.cos() * r, self.wander_phase.sin() * r);
                self.hover_timer = 1.1 + 1.9 * ((self.wander_phase * 1.9).cos() * 0.5 + 0.5);
            }
            let target_xz = self.home + self.target_offset;
            let base_y = terrain_height(target_xz).max(0.05);
            let target_y = base_y + self.base_height + 0.22 * (time * 2.1 + self.wander_phase).sin();
            let target = Vec3::new(target_xz.x, target_y, target_xz.y);
            let to_target = target - self.pos;
            let desired_vel = to_target.clamp_length_max(3.6) * 1.8;
            self.vel = self.vel.lerp(desired_vel, (dt * 4.8).min(1.0));
        } else {
            // Lazy meandering figure-8 drift over wildflower patches
            let w = time * self.wander_speed + self.wander_phase;
            let desired_xz = self.home
                + Vec2::new(
                    w.cos() * self.roam_radius + (w * 2.3).sin() * (self.roam_radius * 0.35),
                    (w * 0.85).sin() * self.roam_radius + (w * 1.7).cos() * (self.roam_radius * 0.3),
                );
            let ground = terrain_height(desired_xz).max(0.45);
            // Tuck downward into grass stalks as rain activity falls
            let shelter_h = self.base_height * (0.18 + 0.82 * activity);
            let bob = (time * 3.1 + self.wander_phase * 2.0).sin() * 0.24 * activity;
            let desired = Vec3::new(desired_xz.x, ground + shelter_h + bob, desired_xz.y);
            let steer = (desired - self.pos) * 1.65;
            self.vel = self.vel.lerp(steer.clamp_length_max(2.1), (dt * 3.2).min(1.0));
        }

        // Gentle camera avoidance scatter when player walks close
        let from_cam = self.pos - cam_pos;
        let dist_sq = from_cam.length_squared();
        let scatter_r = if self.is_dragonfly { 4.2 } else { 4.8 };
        if dist_sq < scatter_r * scatter_r && dist_sq > 1e-4 {
            let dist = dist_sq.sqrt();
            let push = (1.0 - dist / scatter_r).clamp(0.0, 1.0);
            let away = Vec3::new(from_cam.x, (from_cam.y + 0.8).max(0.35), from_cam.z).normalize_or_zero();
            self.vel += away * (push * 6.5 * dt);
            self.scatter_boost = (self.scatter_boost + push * 2.2 * dt).min(1.0);
        } else {
            self.scatter_boost = (self.scatter_boost - dt * 0.9).max(0.0);
        }

        self.pos += self.vel * dt;

        // Keep above ground / water cleanly
        let min_y = if self.is_dragonfly {
            terrain_height(self.pos.xz()).max(0.0) + 0.18
        } else {
            terrain_height(self.pos.xz()).max(0.35) + 0.15
        };
        if self.pos.y < min_y {
            self.pos.y = min_y;
        }

        let horiz = Vec3::new(self.vel.x, self.vel.y * 0.25, self.vel.z);
        if horiz.length_squared() > 0.015 {
            self.fwd = self
                .fwd
                .lerp(horiz.normalize(), (dt * 7.5).min(1.0))
                .normalize_or_zero();
        }
        if self.fwd.length_squared() < 0.5 {
            self.fwd = Vec3::Z;
        }

        let base_freq = if self.is_dragonfly { 28.0 } else { 7.8 };
        let freq = base_freq * (1.0 + 0.65 * self.scatter_boost);
        self.phase = (self.phase + dt * freq * TAU).rem_euclid(TAU);
    }
}

#[derive(Resource, Debug)]
pub struct WildlifeState {
    pub birds: Vec<BirdAgent>,
    pub butterflies: Vec<InsectAgent>,
    pub dragonflies: Vec<InsectAgent>,
    pub insect_activity: f32,
    pub birds_mat: Handle<WildlifeMat>,
    pub butterflies_mat: Handle<WildlifeMat>,
    pub dragonflies_mat: Handle<WildlifeMat>,
}

/// Pure testable helper: insects tuck away automatically when `rain_intensity > 0.25`.
pub fn target_insect_activity(rain_intensity: f32) -> f32 {
    if rain_intensity > RAIN_HIDE_THRESHOLD {
        0.0
    } else {
        1.0 - (rain_intensity / RAIN_HIDE_THRESHOLD).clamp(0.0, 1.0) * 0.35
    }
}

struct Rng(u32);
impl Rng {
    fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

pub fn spawn_initial_birds() -> Vec<BirdAgent> {
    let mut rng = Rng(0xB18D_42F1);
    let mut birds = Vec::with_capacity(BIRD_COUNT);

    // 3 loose flocks circling over the river valley & distant hills:
    // (flock_center, count, radius_range, alt_range, scale_range, cw_sign)
    let flocks: [(Vec2, usize, (f32, f32), (f32, f32), (f32, f32), f32); 3] = [
        // Flock 0: Near-mid river valley (clearly visible from overlook & riverbank!)
        (Vec2::new(4.0, -32.0), 9, (26.0, 56.0), (21.0, 35.0), (1.35, 1.85), 1.0),
        // Flock 1: Mid-far valley & eastern meadow slopes
        (Vec2::new(36.0, -92.0), 8, (36.0, 72.0), (30.0, 47.0), (1.20, 1.65), -1.0),
        // Flock 2: Higher ridge buzzards / swifts wheeling over western/northern hills
        (Vec2::new(-28.0, -76.0), 7, (32.0, 68.0), (36.0, 53.0), (1.30, 1.75), 1.0),
    ];

    for (center, count, r_rng, alt_rng, s_rng, cw) in flocks {
        let base_ang = rng.range(0.0, TAU);
        for i in 0..count {
            let spread = (i as f32 / count as f32) * TAU * 0.65 + rng.range(-0.22, 0.22);
            let angle = (base_ang + spread).rem_euclid(TAU);
            let orbit_radius = rng.range(r_rng.0, r_rng.1);
            let ellipse_ratio = rng.range(0.68, 1.05);
            let orbit_tilt = rng.range(-0.45, 0.45);
            let base_alt = rng.range(alt_rng.0, alt_rng.1).clamp(BIRD_MIN_ALT + 2.0, BIRD_MAX_ALT - 2.0);
            let mut agent = BirdAgent {
                flock_center: center + Vec2::new(rng.range(-10.0, 10.0), rng.range(-10.0, 10.0)),
                orbit_radius,
                ellipse_ratio,
                orbit_tilt,
                angle,
                angular_speed: cw * rng.range(0.11, 0.19),
                base_alt,
                alt_amp: rng.range(1.6, 3.8),
                alt_phase: rng.range(0.0, TAU),
                scale: rng.range(s_rng.0, s_rng.1),
                tint: rng.next_f32(),
                flap_phase: rng.range(0.0, TAU),
                flap_freq: rng.range(3.2, 4.8),
                cycle_timer: rng.range(0.0, 8.0),
                cycle_period: rng.range(6.5, 11.5),
                glide_fraction: rng.range(0.55, 0.78),
                pos: Vec3::ZERO,
                fwd: Vec3::Z,
                bank: 0.0,
                flap_amp: 0.4,
                glide: 0.6,
            };
            // Initialize exact starting pos & tangent forward
            agent.step(0.016, 0.0, Vec2::X, 1.0);
            agent.step(0.016, 0.016, Vec2::X, 1.0);
            birds.push(agent);
        }
    }
    birds
}

pub fn spawn_initial_insects() -> (Vec<InsectAgent>, Vec<InsectAgent>) {
    let mut rng = Rng(0x7F31_9A25);
    let mut butterflies = Vec::with_capacity(BUTTERFLY_COUNT);
    let mut dragonflies = Vec::with_capacity(DRAGONFLY_COUNT);

    // 16 butterflies near the sunny overlook wildflower meadow (immediately visible in foreground!)
    // + 16 butterflies across sunny mid-meadow slopes.
    for i in 0..BUTTERFLY_COUNT {
        let is_foreground = i < 16;
        let mut home = if is_foreground {
            // Sunny foreground overlook cone from (-58, 42) toward (18, -52)
            let fwd_d = rng.range(4.2, 15.5);
            let side_d = rng.range(-7.5, 7.5);
            Vec2::new(-58.0, 42.0)
                + Vec2::new(0.629, -0.778) * fwd_d
                + Vec2::new(0.778, 0.629) * side_d
        } else {
            Vec2::new(rng.range(-48.0, 26.0), rng.range(-64.0, 24.0))
        };

        // Nudge out of the river channel onto sunny meadow turf
        let rc = river_center(home.y);
        let rw = river_half_width(home.y);
        if (home.x - rc).abs() < rw + 6.0 {
            let side = if home.x < rc { -1.0 } else { 1.0 };
            home.x = rc + side * (rw + 10.0 + rng.range(2.0, 14.0));
        }

        let ground = terrain_height(home).max(0.5);
        let base_h = if is_foreground {
            rng.range(1.25, 2.35)
        } else {
            rng.range(0.95, 2.15)
        };
        butterflies.push(InsectAgent {
            home,
            roam_radius: rng.range(2.4, 6.2),
            pos: Vec3::new(home.x, ground + base_h, home.y),
            vel: Vec3::ZERO,
            fwd: Vec3::new(rng.range(-1.0, 1.0), 0.0, rng.range(-1.0, 1.0)).normalize_or_zero(),
            phase: rng.range(0.0, TAU),
            wander_phase: rng.range(0.0, TAU),
            wander_speed: rng.range(0.32, 0.58),
            base_height: base_h,
            scale: rng.range(0.15, 0.21),
            tint: rng.next_f32(),
            is_dragonfly: false,
            scatter_boost: 0.0,
            hover_timer: 0.0,
            target_offset: Vec2::ZERO,
        });
    }

    // 16 river dragonflies patrolling along the meandering banks & reed edges
    for i in 0..DRAGONFLY_COUNT {
        let z = -88.0 + (i as f32 / DRAGONFLY_COUNT as f32) * 105.0 + rng.range(-4.0, 4.0);
        let rc = river_center(z);
        let rw = river_half_width(z);
        let bank_side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let x = rc + bank_side * (rw * rng.range(0.55, 1.18));
        let home = Vec2::new(x, z);
        let ground = terrain_height(home).max(0.05);
        let base_h = rng.range(0.35, 1.35);
        dragonflies.push(InsectAgent {
            home,
            roam_radius: rng.range(2.6, 6.2),
            pos: Vec3::new(x, ground + base_h, z),
            vel: Vec3::ZERO,
            fwd: Vec3::new(rng.range(-1.0, 1.0), 0.0, rng.range(-1.0, 1.0)).normalize_or_zero(),
            phase: rng.range(0.0, TAU),
            wander_phase: rng.range(0.0, TAU),
            wander_speed: rng.range(0.8, 1.4),
            base_height: base_h,
            scale: rng.range(0.13, 0.19),
            tint: rng.next_f32(),
            is_dragonfly: true,
            scatter_boost: 0.0,
            hover_timer: rng.range(0.2, 2.0),
            target_offset: Vec2::ZERO,
        });
    }

    (butterflies, dragonflies)
}

struct MeshBuilder {
    pos: Vec<[f32; 3]>,
    norm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl MeshBuilder {
    fn new() -> Self {
        Self {
            pos: Vec::new(),
            norm: Vec::new(),
            uv: Vec::new(),
            col: Vec::new(),
            idx: Vec::new(),
        }
    }

    fn push_v(&mut self, p: [f32; 3], n: [f32; 3], uv: [f32; 2], c: [f32; 4]) -> u32 {
        let id = self.pos.len() as u32;
        self.pos.push(p);
        self.norm.push(n);
        self.uv.push(uv);
        self.col.push(c);
        id
    }

    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend([a, b, c]);
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.idx.extend([a, b, c, a, c, d]);
    }

    fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.norm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
        .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Sculpted soaring bird silhouette (streamlined 3D body, fanned wedge tail, cambered swept wings
/// with 4 span stations for articulated 2-joint flapping in the vertex shader).
fn build_flock_mesh(count: usize) -> Mesh {
    let mut mb = MeshBuilder::new();
    for i in 0..count {
        let fi = i as f32;
        // Streamlined body + fanned tail (along +Z nose to -Z tail)
        let nose = mb.push_v([0.0, 0.01, 0.34], [0.0, 0.3, 0.95], [fi, 0.0], [0.0, 0.0, 0.0, 0.0]);
        let top = mb.push_v([0.0, 0.055, 0.06], [0.0, 1.0, 0.0], [fi, 0.0], [0.0, 0.35, 0.0, 0.0]);
        let belly = mb.push_v([0.0, -0.048, 0.05], [0.0, -1.0, 0.0], [fi, 0.0], [0.0, 0.35, 0.0, 0.0]);
        let body_l = mb.push_v([-0.055, 0.0, 0.04], [-1.0, 0.0, 0.0], [fi, 0.05], [0.0, 0.4, 0.0, 0.0]);
        let body_r = mb.push_v([0.055, 0.0, 0.04], [1.0, 0.0, 0.0], [fi, 0.05], [0.0, 0.4, 0.0, 0.0]);
        let tail_root = mb.push_v([0.0, 0.008, -0.18], [0.0, 1.0, 0.0], [fi, 0.0], [0.0, 0.75, 0.0, 0.0]);
        let tail_l = mb.push_v([-0.105, 0.012, -0.37], [0.0, 1.0, 0.0], [fi, 0.12], [0.0, 1.0, 0.0, 0.0]);
        let tail_c = mb.push_v([0.0, 0.006, -0.33], [0.0, 1.0, 0.0], [fi, 0.08], [0.0, 1.0, 0.0, 0.0]);
        let tail_r = mb.push_v([0.105, 0.012, -0.37], [0.0, 1.0, 0.0], [fi, 0.12], [0.0, 1.0, 0.0, 0.0]);

        // Body diamond hull
        mb.tri(nose, body_l, top);
        mb.tri(nose, top, body_r);
        mb.tri(nose, belly, body_l);
        mb.tri(nose, body_r, belly);
        mb.tri(top, body_l, tail_root);
        mb.tri(top, tail_root, body_r);
        mb.tri(belly, tail_root, body_l);
        mb.tri(belly, body_r, tail_root);
        // Forked red-kite / swallow tail fan
        mb.tri(tail_root, tail_l, tail_c);
        mb.tri(tail_root, tail_c, tail_r);

        // Articulated cambered swept wings: 5 spanwise ribs from shoulder (0.045) to tapered wingtip (0.50)
        // Each station: (x_dist, lead_z, trail_z, camber_y, span_t)
        let ribs: [(f32, f32, f32, f32, f32); 5] = [
            (0.045, 0.13, -0.11, 0.018, 0.05),
            (0.18, 0.16, -0.09, 0.030, 0.34),
            (0.32, 0.12, -0.085, 0.022, 0.62),
            (0.44, 0.02, -0.115, 0.008, 0.86),
            (0.51, -0.075, -0.135, -0.004, 1.00),
        ];

        for &wsign in &[-1.0f32, 1.0f32] {
            let mut lead_ids = [0u32; 5];
            let mut trail_ids = [0u32; 5];
            for (k, &(xd, lz, tz, cy, st)) in ribs.iter().enumerate() {
                let x = wsign * xd;
                let part = if st > 0.65 { 2.0 } else { 1.0 };
                lead_ids[k] = mb.push_v([x, cy, lz], [0.0, 0.96, 0.25], [fi, st], [wsign, 0.0, part, 0.0]);
                trail_ids[k] = mb.push_v([x, cy - 0.012, tz], [0.0, 0.96, -0.25], [fi, st], [wsign, 1.0, part, 0.0]);
            }
            for k in 0..4 {
                mb.quad(lead_ids[k], lead_ids[k + 1], trail_ids[k + 1], trail_ids[k]);
            }
            // Feathered primary wingtip point
            let tip = mb.push_v(
                [wsign * 0.56, -0.008, -0.145],
                [0.0, 1.0, 0.0],
                [fi, 1.0],
                [wsign, 0.5, 2.0, 0.0],
            );
            mb.tri(lead_ids[4], tip, trail_ids[4]);
        }
    }
    mb.finish()
}

/// Sculpted double-wing meadow butterfly mesh (slender body + curved forewings & rounded hindwings).
fn build_butterfly_mesh(count: usize) -> Mesh {
    let mut mb = MeshBuilder::new();
    for i in 0..count {
        let fi = i as f32;
        // Slender thorax/abdomen
        let head = mb.push_v([0.0, 0.01, 0.24], [0.0, 1.0, 0.0], [fi, 0.0], [0.0, 0.0, 0.0, 0.0]);
        let bl = mb.push_v([-0.032, 0.0, 0.02], [-1.0, 0.4, 0.0], [fi, 0.0], [0.0, 0.5, 0.0, 0.0]);
        let br = mb.push_v([0.032, 0.0, 0.02], [1.0, 0.4, 0.0], [fi, 0.0], [0.0, 0.5, 0.0, 0.0]);
        let tail = mb.push_v([0.0, -0.008, -0.28], [0.0, 1.0, 0.0], [fi, 0.0], [0.0, 1.0, 0.0, 0.0]);
        mb.tri(head, bl, br);
        mb.tri(bl, tail, br);

        for &wsign in &[-1.0f32, 1.0f32] {
            // Forewing (swept broad fan)
            let f_root = mb.push_v([wsign * 0.02, 0.0, 0.08], [0.0, 1.0, 0.0], [fi, 0.05], [wsign, 0.1, 1.0, 0.0]);
            let f_lead = mb.push_v([wsign * 0.42, 0.015, 0.34], [0.0, 1.0, 0.0], [fi, 0.85], [wsign, 0.0, 1.0, 0.0]);
            let f_tip = mb.push_v([wsign * 0.54, 0.01, 0.16], [0.0, 1.0, 0.0], [fi, 1.0], [wsign, 0.45, 1.0, 0.0]);
            let f_out = mb.push_v([wsign * 0.40, 0.0, -0.06], [0.0, 1.0, 0.0], [fi, 0.82], [wsign, 0.9, 1.0, 0.0]);
            let f_in = mb.push_v([wsign * 0.02, 0.0, -0.05], [0.0, 1.0, 0.0], [fi, 0.05], [wsign, 0.8, 1.0, 0.0]);
            mb.tri(f_root, f_lead, f_tip);
            mb.tri(f_root, f_tip, f_out);
            mb.tri(f_root, f_out, f_in);

            // Hindwing (rounded overlapping lower wing, slightly lagged in vertex shader via wing_pair=1.0)
            let h_root = mb.push_v([wsign * 0.02, -0.004, -0.02], [0.0, 1.0, 0.0], [fi, 0.05], [wsign, 0.2, 1.0, 1.0]);
            let h_out = mb.push_v([wsign * 0.36, -0.004, -0.10], [0.0, 1.0, 0.0], [fi, 0.78], [wsign, 0.4, 1.0, 1.0]);
            let h_tip = mb.push_v([wsign * 0.32, -0.006, -0.34], [0.0, 1.0, 0.0], [fi, 0.90], [wsign, 0.85, 1.0, 1.0]);
            let h_in = mb.push_v([wsign * 0.06, -0.006, -0.32], [0.0, 1.0, 0.0], [fi, 0.25], [wsign, 1.0, 1.0, 1.0]);
            mb.quad(h_root, h_out, h_tip, h_in);
        }
    }
    mb.finish()
}

/// Sculpted river dragonfly mesh (elongated iridescent needle abdomen + 4 slender gossamer wings).
fn build_dragonfly_mesh(count: usize) -> Mesh {
    let mut mb = MeshBuilder::new();
    for i in 0..count {
        let fi = i as f32;
        // Elongated head + thorax + slender abdomen along Z
        let head = mb.push_v([0.0, 0.015, 0.32], [0.0, 0.7, 0.7], [fi, 0.0], [0.0, 0.0, 0.0, 0.0]);
        let tl = mb.push_v([-0.045, 0.0, 0.14], [-1.0, 0.3, 0.0], [fi, 0.0], [0.0, 0.2, 0.0, 0.0]);
        let tr = mb.push_v([0.045, 0.0, 0.14], [1.0, 0.3, 0.0], [fi, 0.0], [0.0, 0.2, 0.0, 0.0]);
        let top = mb.push_v([0.0, 0.042, 0.14], [0.0, 1.0, 0.0], [fi, 0.0], [0.0, 0.2, 0.0, 0.0]);
        let mid_l = mb.push_v([-0.022, 0.0, -0.22], [-1.0, 0.5, 0.0], [fi, 0.0], [0.0, 0.65, 0.0, 0.0]);
        let mid_r = mb.push_v([0.022, 0.0, -0.22], [1.0, 0.5, 0.0], [fi, 0.0], [0.0, 0.65, 0.0, 0.0]);
        let tail = mb.push_v([0.0, -0.005, -0.64], [0.0, 1.0, 0.0], [fi, 0.0], [0.0, 1.0, 0.0, 0.0]);

        mb.tri(head, tl, top);
        mb.tri(head, top, tr);
        mb.quad(tl, mid_l, mid_r, tr);
        mb.tri(top, tl, mid_l);
        mb.tri(top, mid_r, tr);
        mb.tri(mid_l, tail, mid_r);

        for &wsign in &[-1.0f32, 1.0f32] {
            // Forewing pair (wing_pair = 0.0) and Hindwing pair (wing_pair = 1.0)
            for &(z_off, span_w, chord_h, pair) in &[
                (0.14f32, 0.56f32, 0.068f32, 0.0f32),
                (0.02f32, 0.52f32, 0.072f32, 1.0f32),
            ] {
                let r0 = mb.push_v([wsign * 0.03, 0.02, z_off + chord_h * 0.35], [0.0, 1.0, 0.0], [fi, 0.05], [wsign, 0.0, 1.0, pair]);
                let r1 = mb.push_v([wsign * 0.03, 0.02, z_off - chord_h * 0.45], [0.0, 1.0, 0.0], [fi, 0.05], [wsign, 1.0, 1.0, pair]);
                let m0 = mb.push_v([wsign * (span_w * 0.68), 0.022, z_off + chord_h * 0.55], [0.0, 1.0, 0.0], [fi, 0.7], [wsign, 0.0, 1.0, pair]);
                let m1 = mb.push_v([wsign * (span_w * 0.68), 0.022, z_off - chord_h * 0.65], [0.0, 1.0, 0.0], [fi, 0.7], [wsign, 1.0, 1.0, pair]);
                let tip = mb.push_v([wsign * span_w, 0.02, z_off], [0.0, 1.0, 0.0], [fi, 1.0], [wsign, 0.5, 1.0, pair]);
                mb.quad(r0, m0, m1, r1);
                mb.tri(m0, tip, m1);
            }
        }
    }
    mb.finish()
}

pub struct WildlifePlugin;

impl Plugin for WildlifePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<WildlifeMat> {
            prepass_enabled: false,
            shadows_enabled: false,
            ..default()
        })
        .add_systems(Startup, setup_wildlife.after(super::setup))
        .add_systems(Update, update_wildlife.after(super::sync_materials));
    }
}

fn setup_wildlife(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<WildlifeMat>>,
    weather: Res<WeatherState>,
) {
    let birds = spawn_initial_birds();
    let (butterflies, dragonflies) = spawn_initial_insects();
    let insect_activity = target_insect_activity(weather.rain_intensity);

    let mut bird_u = WildlifeUniforms::default();
    bird_u.anim = Vec4::new(0.0, 0.0, weather.rain_intensity, weather.overcast);
    let birds_mat = mats.add(WildlifeMat { uniforms: bird_u });

    let mut bfly_u = WildlifeUniforms::default();
    bfly_u.anim = Vec4::new(0.0, 1.0, weather.rain_intensity, weather.overcast);
    let butterflies_mat = mats.add(WildlifeMat { uniforms: bfly_u });

    let mut dfly_u = WildlifeUniforms::default();
    dfly_u.anim = Vec4::new(0.0, 2.0, weather.rain_intensity, weather.overcast);
    let dragonflies_mat = mats.add(WildlifeMat { uniforms: dfly_u });

    commands.spawn((
        Name::new("Soaring Birds"),
        Mesh3d(meshes.add(build_flock_mesh(BIRD_COUNT))),
        MeshMaterial3d(birds_mat.clone()),
        NoFrustumCulling,
        NotShadowCaster,
    ));

    commands.spawn((
        Name::new("Meadow Butterflies"),
        Mesh3d(meshes.add(build_butterfly_mesh(BUTTERFLY_COUNT))),
        MeshMaterial3d(butterflies_mat.clone()),
        NoFrustumCulling,
        NotShadowCaster,
    ));

    commands.spawn((
        Name::new("River Dragonflies"),
        Mesh3d(meshes.add(build_dragonfly_mesh(DRAGONFLY_COUNT))),
        MeshMaterial3d(dragonflies_mat.clone()),
        NoFrustumCulling,
        NotShadowCaster,
    ));

    commands.insert_resource(WildlifeState {
        birds,
        butterflies,
        dragonflies,
        insect_activity,
        birds_mat,
        butterflies_mat,
        dragonflies_mat,
    });
}

#[allow(clippy::too_many_arguments)]
fn update_wildlife(
    time: Res<Time>,
    state: Res<SceneState>,
    wind_field: Res<WindField>,
    weather: Res<WeatherState>,
    cam: Single<&Transform, With<DownsCamera>>,
    mut wildlife: ResMut<WildlifeState>,
    mut mats: ResMut<Assets<WildlifeMat>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = wind_field.time;
    let cam_pos = cam.translation;

    // Insects tuck away smoothly when rain_intensity > 0.25
    let target_act = target_insect_activity(weather.rain_intensity);
    let act_rate = 1.0 - (-dt * 2.4).exp();
    wildlife.insect_activity += (target_act - wildlife.insect_activity) * act_rate;
    let activity = wildlife.insect_activity;

    for bird in &mut wildlife.birds {
        bird.step(dt, t, wind_field.main_dir, wind_field.strength * weather.wind_boost());
    }
    for b in &mut wildlife.butterflies {
        b.step(dt, t, cam_pos, activity);
    }
    for d in &mut wildlife.dragonflies {
        d.step(dt, t, cam_pos, activity);
    }

    let sun_dir = if state.golden_hour {
        Vec3::new(0.64, 0.165, -0.75).normalize()
    } else {
        Vec3::new(0.68, 0.57, -0.55).normalize()
    };
    let lighting = sun_dir.extend(weather.day_factor());
    let base_cover = 0.47 + 0.06 * (t * 0.025).sin();
    let sky_state = Vec4::new(
        state.drift.x,
        state.drift.y,
        weather.cloud_cover(base_cover),
        wind_field.strength * weather.wind_boost(),
    );

    // Upload birds (1 draw call)
    if let Some(m) = mats.get_mut(&wildlife.birds_mat) {
        m.uniforms.lighting = lighting;
        m.uniforms.sky_state = sky_state;
        m.uniforms.anim = Vec4::new(t, 0.0, weather.rain_intensity, weather.overcast);
        for (i, b) in wildlife.birds.iter().enumerate().take(MAX_INSTANCES) {
            m.uniforms.pos_scale[i] = Vec4::new(b.pos.x, b.pos.y, b.pos.z, b.scale);
            m.uniforms.fwd_bank[i] = Vec4::new(b.fwd.x, b.fwd.y, b.fwd.z, b.bank);
            m.uniforms.wing_style[i] = Vec4::new(b.flap_phase, b.flap_amp, b.tint, b.glide);
        }
    }

    // Upload meadow butterflies (1 draw call; tucked away automatically when rain > 0.25)
    let insect_vis = ((activity - 0.05) / 0.95).clamp(0.0, 1.0);
    if let Some(m) = mats.get_mut(&wildlife.butterflies_mat) {
        m.uniforms.lighting = lighting;
        m.uniforms.sky_state = sky_state;
        m.uniforms.anim = Vec4::new(t, 1.0, weather.rain_intensity, weather.overcast);
        for (i, b) in wildlife.butterflies.iter().enumerate().take(MAX_INSTANCES) {
            let s = if insect_vis < 0.02 { 0.0 } else { b.scale * insect_vis };
            m.uniforms.pos_scale[i] = Vec4::new(b.pos.x, b.pos.y, b.pos.z, s);
            m.uniforms.fwd_bank[i] = Vec4::new(b.fwd.x, b.fwd.y, b.fwd.z, 0.0);
            m.uniforms.wing_style[i] = Vec4::new(b.phase, 0.85 + 0.25 * b.scatter_boost, b.tint, 0.0);
        }
    }

    // Upload river dragonflies (1 draw call; tucked away automatically when rain > 0.25)
    if let Some(m) = mats.get_mut(&wildlife.dragonflies_mat) {
        m.uniforms.lighting = lighting;
        m.uniforms.sky_state = sky_state;
        m.uniforms.anim = Vec4::new(t, 2.0, weather.rain_intensity, weather.overcast);
        for (i, d) in wildlife.dragonflies.iter().enumerate().take(MAX_INSTANCES) {
            let s = if insect_vis < 0.02 { 0.0 } else { d.scale * insect_vis };
            m.uniforms.pos_scale[i] = Vec4::new(d.pos.x, d.pos.y, d.pos.z, s);
            m.uniforms.fwd_bank[i] = Vec4::new(d.fwd.x, d.fwd.y, d.fwd.z, 0.0);
            m.uniforms.wing_style[i] = Vec4::new(d.phase, 1.0, d.tint, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn birds_stay_within_altitude_bounds_across_flight() {
        let mut birds = spawn_initial_birds();
        assert_eq!(birds.len(), BIRD_COUNT);
        for step in 0..400 {
            let t = step as f32 * 0.05;
            for b in &mut birds {
                b.step(0.05, t, Vec2::new(0.8, 0.6).normalize(), 1.2);
                assert!(
                    b.pos.y >= BIRD_MIN_ALT && b.pos.y <= BIRD_MAX_ALT,
                    "bird altitude {} out of bounds [{}..={}]",
                    b.pos.y,
                    BIRD_MIN_ALT,
                    BIRD_MAX_ALT
                );
                assert!(b.fwd.length() > 0.9 && b.fwd.length() < 1.1);
                assert!(b.bank.abs() <= 0.63);
            }
        }
    }

    #[test]
    fn butterflies_suppress_in_rain_and_scatter_from_camera() {
        assert!(target_insect_activity(0.0) > 0.99);
        assert!(target_insect_activity(0.20) > 0.5);
        assert_eq!(target_insect_activity(0.26), 0.0);
        assert_eq!(target_insect_activity(1.0), 0.0);

        let (mut butterflies, dragonflies) = spawn_initial_insects();
        assert_eq!(butterflies.len(), BUTTERFLY_COUNT);
        assert_eq!(dragonflies.len(), DRAGONFLY_COUNT);

        // Place camera right next to butterfly 0 and verify it scatters away
        let b = &mut butterflies[0];
        let cam_pos = b.pos + Vec3::new(0.8, 0.0, 0.0);
        let initial_dist = b.pos.distance(cam_pos);
        for step in 0..30 {
            b.step(0.03, step as f32 * 0.03, cam_pos, 1.0);
        }
        assert!(
            b.pos.distance(cam_pos) > initial_dist,
            "butterfly did not scatter away from nearby camera"
        );
        assert!(b.scatter_boost > 0.0);
    }
}
