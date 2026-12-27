//! Living river ecosystem for `downs`:
//! 1. 32x32 moving shallow-water wave/ripple PDE patch (wading wakes, boulder current ripples,
//!    and fish surface rings) uploaded to an Rgba16Float texture sampled by `downs_water.wgsl`.
//! 2. Deterministic world-locked mossy riverbank/riverbed boulder clusters, emergent bank reeds,
//!    floating lily pads, and downstream-trailing submerged water-weeds.
//! 3. Smooth boids-schooling river fish pods with current-facing alignment, channel & boulder
//!    obstacle avoidance, player-proximity darting, and vertex-shader tail-swish animation.

use super::*;
use bevy::{
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
};
use std::{collections::HashMap, f32::consts::TAU};

pub const RIPPLE_N: usize = 32;
pub const RIPPLE_CELL: f32 = 0.45;
pub const RIPPLE_DT: f32 = 1.0 / 60.0;
pub const MAX_WATER_BOULDERS: usize = 8;
pub const FISH_MAX_Y: f32 = -0.18;
pub const FISH_MIN_BED_CLEARANCE: f32 = 0.12;

/// Marker + world-space horizontal collider radius attached to every procedural river boulder
/// so `fauna` (ducks, deer, etc.) steer cleanly around every stone in the channel.
#[derive(Component, Clone, Copy, Debug)]
pub struct RiverStone {
    pub radius: f32,
}

const STRIP_LEN: f32 = 12.0;
const STRIP_RADIUS: i32 = 5;
const POD_COUNT: usize = 4;
const FISH_PER_POD: usize = 9;

/// System set for `river_life::update` so dependent systems (like `fauna`) run after river strips stream.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct RiverLifeSet;

pub struct RiverLifePlugin;

impl Plugin for RiverLifePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<RiverLifeMat> {
            prepass_enabled: false,
            shadows_enabled: false,
            ..default()
        })
        .add_plugins(MaterialPlugin::<RiverSurface> {
            prepass_enabled: false,
            shadows_enabled: false,
            ..default()
        })
        .add_systems(Startup, init.after(woods::init))
        .add_systems(Update, update.in_set(RiverLifeSet).after(sync_materials));
    }
}

// Keep the opaque bed and the transparent interface in separate passes. Both
// share the scene lighting and texture bindings supplied by sync_materials.
type RiverSurface = ExtendedMaterial<DownsWaterMat, CurrentMap>;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct CurrentMap {
    #[texture(100)]
    field: Handle<Image>,
    #[uniform(101)]
    center: Vec2,
}

impl MaterialExtension for CurrentMap {
    fn alpha_mode() -> Option<AlphaMode> {
        Some(AlphaMode::Blend)
    }

    fn specialize(
        _: &bevy::pbr::MaterialExtensionPipeline,
        desc: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialExtensionKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        desc.primitive.cull_mode = None;
        desc.vertex.shader_defs.push("RIVER_SURFACE".into());
        if let Some(frag) = &mut desc.fragment {
            frag.shader_defs.push("RIVER_SURFACE".into());
        }
        Ok(())
    }
}

const FLOW_N: usize = 320;
const FLOW_SPAN: f32 = 64.0;

/// Uniform current plus a cylinder doublet. The velocity normal to the
/// waterline cancels at the nose and the tangential velocity doubles at the sides.
fn rock_flow(offset: Vec2, radius: f32, flow: Vec2) -> Vec4 {
    let d2 = offset.length_squared().max(1e-6);
    let d = d2.sqrt();
    let n = offset / d;
    let along = flow.dot(offset);
    let across = flow.perp_dot(offset);
    let r = radius.max(0.1);
    let strength = (r * r / d2).min(1.0) * (1.0 - smoothstep(2.0 * r, 4.0 * r, d));
    let delta = (flow - 2.0 * flow.dot(n) * n) * strength;
    let rim = (1.0 - smoothstep(0.0, 0.36 + r * 0.13, (d - r).abs()))
        * (1.0 - smoothstep(-0.45, 0.84, along / r));
    let lee = smoothstep(0.15, 1.2, along / r)
        * (1.0 - smoothstep(1.4 * r, 4.0 * r + 1.0, along))
        * (1.0 - smoothstep(0.38, 1.26, across.abs() / r));
    Vec4::new(delta.x, delta.y, rim, lee)
}

impl CurrentMap {
    // World-locked 20 cm texels. Only rasterize the rocks' support rectangles
    // when the player crosses an 8 m tile, never a per-pixel list of boulders.
    fn refresh(&mut self, camera: Vec2, rocks: &[RiverBoulder], images: &mut Assets<Image>) {
        let center = (camera / 8.0).round() * 8.0;
        if self.center == center {
            return;
        }
        if self.center.is_finite() && (camera.x - river_center(camera.y)).abs() > 64.0 {
            // The texture is faded out beyond its world-space footprint.
            return;
        }
        self.center = center;
        let origin = center - Vec2::splat(FLOW_SPAN * 0.5);
        let cell = FLOW_SPAN / FLOW_N as f32;
        let mut field = vec![Vec4::ZERO; FLOW_N * FLOW_N];
        for b in rocks {
            let reach = Vec2::splat(b.radius * 4.0 + 1.0);
            let lo = ((b.pos - reach - origin) / cell)
                .floor()
                .max(Vec2::ZERO)
                .as_uvec2();
            let hi = ((b.pos + reach - origin) / cell)
                .ceil()
                .min(Vec2::splat(FLOW_N as f32))
                .as_uvec2();
            let flow = river_flow_dir(b.pos.y);
            for y in lo.y..hi.y {
                for x in lo.x..hi.x {
                    let p = origin + (Vec2::new(x as f32, y as f32) + 0.5) * cell;
                    let f = rock_flow(p - b.pos, b.radius, flow) * b.emerg;
                    let dst = &mut field[y as usize * FLOW_N + x as usize];
                    dst.x += f.x;
                    dst.y += f.y;
                    dst.z = dst.z.max(f.z);
                    dst.w = dst.w.max(f.w);
                }
            }
        }
        let pixels = images.get_mut(&self.field).unwrap().data.as_mut().unwrap();
        for (pixel, v) in pixels.chunks_exact_mut(8).zip(field) {
            for (dst, value) in pixel.chunks_exact_mut(2).zip(v.to_array()) {
                dst.copy_from_slice(&f32_to_f16_bits(value).to_le_bytes());
            }
        }
    }
}

/// Downstream tangent direction matching `assets/downs_water.wgsl`.
#[inline]
pub fn river_flow_dir(z: f32) -> Vec2 {
    let slope_x =
        44.0 * 0.0068 * (z * 0.0068 + 0.35).cos() + 19.0 * 0.0155 * (z * 0.0155 - 0.8).cos();
    Vec2::new(slope_x, 1.0).normalize()
}

/// Unified GPU-instanced material for boulders, emergent reeds, lily pads, submerged weeds, and fish.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct RiverLifeMat {
    /// xyz = sun_dir, w = kind (0=boulder, 1=reeds, 2=lily_pad, 3=submerged_weed, 4=fish, 5=shadow)
    #[uniform(0)]
    pub sun_kind: Vec4,
    /// xy = wind_center, z = time, w = wind_strength
    #[uniform(1)]
    pub breeze: Vec4,
    /// xy = cloud_drift, z = cloud_cover, w = wind_span
    #[uniform(2)]
    pub sky: Vec4,
    #[texture(3)]
    #[sampler(4)]
    pub diffuse: Handle<Image>,
    #[texture(5)]
    pub shade: Handle<Image>,
    #[texture(6)]
    pub wind: Handle<Image>,
    #[texture(7)]
    pub clouds: Handle<Image>,
    #[uniform(8)]
    pub daylight: f32,
}

impl Material for RiverLifeMat {
    fn vertex_shader() -> ShaderRef {
        "downs_river_life.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }
    fn alpha_mode(&self) -> AlphaMode {
        if self.sun_kind.w > 4.5 {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        }
    }
    fn depth_bias(&self) -> f32 {
        // Draw bed shadows before the transparent water, even when the camera
        // moves across the origin of the radial water mesh.
        if self.sun_kind.w > 4.5 { -2000.0 } else { 0.0 }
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

#[derive(Clone, Copy, Default)]
struct RippleCell {
    height: f32,
    velocity: f32,
    depth: f32,
    obstacle: f32,
}

/// 32x32 moving shallow-water wave patch (adapted from `src/ripples.rs` for `downs::terrain_height`).
pub struct RipplePatch {
    origin: Option<IVec2>,
    cells: [[RippleCell; RIPPLE_N]; RIPPLE_N],
    elapsed: f32,
    remaining: f32,
}

impl Default for RipplePatch {
    fn default() -> Self {
        Self {
            origin: None,
            cells: [[RippleCell::default(); RIPPLE_N]; RIPPLE_N],
            elapsed: 0.0,
            remaining: 0.0,
        }
    }
}

impl RipplePatch {
    /// Recenter the world-locked 32x32 wave grid around `p`, preserving overlapping wave state
    /// and sampling the riverbed/puddle depth only on newly uncovered strips.
    pub fn center(&mut self, p: Vec2, obstacles: &[(Vec2, f32)]) {
        let origin = (p / RIPPLE_CELL).floor().as_ivec2() - IVec2::splat((RIPPLE_N / 2) as i32);
        if self.origin == Some(origin) {
            return;
        }
        let old = self.cells;
        let prev_origin = self.origin;
        for (y, row) in self.cells.iter_mut().enumerate() {
            for (x, c) in row.iter_mut().enumerate() {
                let q = origin + IVec2::new(x as i32, y as i32);
                *c = prev_origin
                    .and_then(|base| {
                        let i = q - base;
                        if i.x >= 0 && i.y >= 0 {
                            old.get(i.y as usize)?.get(i.x as usize).copied()
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| {
                        let wp = q.as_vec2() * RIPPLE_CELL;
                        let h = terrain_height(wp);
                        let river_d = (-h).max(0.0);
                        let pud_d = puddle_depth(wp, h).max(0.0);
                        let mut depth = river_d.max(pud_d).clamp(0.0, 0.9);
                        let mut obs = 0.0f32;
                        for &(bp, rad) in obstacles {
                            let d = wp.distance(bp);
                            if d < rad * 0.72 {
                                depth = 0.0;
                                obs = 1.0;
                                break;
                            } else if d < rad * 1.38 {
                                let w = 1.0 - (d - rad * 0.72) / (rad * 0.66).max(0.05);
                                obs = obs.max(w);
                            }
                        }
                        RippleCell {
                            height: 0.0,
                            velocity: 0.0,
                            depth,
                            obstacle: obs,
                        }
                    });
            }
        }
        self.origin = Some(origin);
    }

    /// Inject a circular surface disturbance at `world_pos`.
    pub fn disturb(&mut self, world_pos: Vec2, strength: f32, radius_cells: f32) {
        let Some(origin) = self.origin else {
            return;
        };
        let base = origin.as_vec2();
        let local = world_pos / RIPPLE_CELL - base;
        let r2_max = radius_cells * radius_cells;
        if local.x < -radius_cells
            || local.y < -radius_cells
            || local.x > RIPPLE_N as f32 + radius_cells
            || local.y > RIPPLE_N as f32 + radius_cells
        {
            return;
        }
        let mut hit_wet = false;
        for (y, row) in self.cells.iter_mut().enumerate() {
            for (x, c) in row.iter_mut().enumerate() {
                if c.depth <= 0.0 {
                    continue;
                }
                let r2 = local.distance_squared(Vec2::new(x as f32, y as f32));
                if r2 < r2_max {
                    let norm_r2 = r2 / r2_max.max(1e-4);
                    c.velocity -= strength * (1.0 - norm_r2 * 0.62) * (-norm_r2 * 2.1).exp();
                    hit_wet = true;
                }
            }
        }
        if hit_wet {
            self.remaining = self.remaining.max(3.5);
        }
    }

    /// Step the linear shallow-water wave equation once (DT = 1/60 s, Courant <= 0.12).
    pub fn tick(&mut self) {
        let old = self.cells;
        let coeff = 9.81 * RIPPLE_DT / (RIPPLE_CELL * RIPPLE_CELL);
        for y in 1..RIPPLE_N - 1 {
            for x in 1..RIPPLE_N - 1 {
                let c = &mut self.cells[y][x];
                if c.depth <= 0.0 {
                    c.height = 0.0;
                    c.velocity = 0.0;
                    continue;
                }
                let mut flux = 0.0;
                for n in [old[y][x - 1], old[y][x + 1], old[y - 1][x], old[y + 1][x]] {
                    flux += c.depth.min(n.depth) * (n.height - c.height);
                }
                let edge = x.min(y).min(RIPPLE_N - 1 - x).min(RIPPLE_N - 1 - y);
                let damp = if edge < 4 { 0.78 } else { 0.978 };
                c.velocity = ((c.velocity + coeff * flux) * damp).clamp(-5.0, 5.0);
                c.height = ((c.height + c.velocity * RIPPLE_DT) * damp).clamp(-0.48, 0.48);
            }
        }
        for row in &mut self.cells {
            for x in [0, RIPPLE_N - 1] {
                row[x].height = 0.0;
                row[x].velocity = 0.0;
            }
        }
        for y in [0, RIPPLE_N - 1] {
            for c in &mut self.cells[y] {
                c.height = 0.0;
                c.velocity = 0.0;
            }
        }
    }

    /// Total wave energy across wet cells (used to verify wading/wake injection).
    #[cfg(test)]
    pub fn wake_energy(&self) -> f32 {
        self.cells
            .iter()
            .flatten()
            .filter(|c| c.depth > 0.0)
            .map(|c| c.height * c.height + 0.08 * c.velocity * c.velocity)
            .sum()
    }

    /// Advance simulation time and upload `(slope_x, slope_z, height, foam)` into the 32x32 Rgba16Float buffer.
    /// Returns `(origin_world.x, origin_world.y, inv_span, strength)`.
    pub fn advance_and_pack(
        &mut self,
        center_pos: Vec2,
        obstacles: &[(Vec2, f32)],
        impulses: &[(Vec2, f32, f32)],
        dt: f32,
        pixels: &mut [u8],
    ) -> Vec4 {
        self.center(center_pos, obstacles);
        for &(pos, strength, radius) in impulses {
            self.disturb(pos, strength, radius);
        }
        if self.remaining <= 0.0 {
            pixels.fill(0);
            return Vec4::ZERO;
        }
        self.remaining -= dt;
        if self.remaining <= 0.0 {
            let saved_origin = self.origin;
            for row in &mut self.cells {
                for c in row.iter_mut() {
                    c.height = 0.0;
                    c.velocity = 0.0;
                }
            }
            self.origin = saved_origin;
            self.elapsed = 0.0;
            self.remaining = 0.0;
            pixels.fill(0);
            return Vec4::ZERO;
        }

        self.elapsed += dt.min(0.1);
        while self.elapsed >= RIPPLE_DT {
            self.tick();
            self.elapsed -= RIPPLE_DT;
        }

        let origin = self.origin.unwrap().as_vec2() * RIPPLE_CELL;
        let inv_span = 1.0 / (RIPPLE_N as f32 * RIPPLE_CELL);
        let strength = self.remaining.min(1.0);

        for y in 0..RIPPLE_N {
            for x in 0..RIPPLE_N {
                let (sx, sz) = if x > 0 && x + 1 < RIPPLE_N && y > 0 && y + 1 < RIPPLE_N {
                    let hx = (self.cells[y][x - 1].height - self.cells[y][x + 1].height)
                        / (2.0 * RIPPLE_CELL);
                    let hz = (self.cells[y - 1][x].height - self.cells[y + 1][x].height)
                        / (2.0 * RIPPLE_CELL);
                    (hx, hz)
                } else {
                    (0.0, 0.0)
                };
                let c = self.cells[y][x];
                let foam = (c.height.abs() * 6.8 + c.obstacle * 0.55).clamp(0.0, 1.0);
                let idx = (y * RIPPLE_N + x) * 8;
                let vals = [
                    f32_to_f16_bits(sx),
                    f32_to_f16_bits(sz),
                    f32_to_f16_bits(c.height),
                    f32_to_f16_bits(foam),
                ];
                for (k, bits) in vals.into_iter().enumerate() {
                    let bytes = bits.to_le_bytes();
                    pixels[idx + k * 2] = bytes[0];
                    pixels[idx + k * 2 + 1] = bytes[1];
                }
            }
        }
        Vec4::new(origin.x, origin.y, inv_span, strength)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RiverBoulder {
    pub pos: Vec2,
    pub radius: f32,
    pub emerg: f32,
}

struct RiverStrip {
    entities: Vec<Entity>,
    boulders: Vec<RiverBoulder>,
}

/// Schooling river fish state (pure data so boids & avoidance can be unit tested directly).
#[derive(Clone, Copy, Debug)]
pub struct FishAgent {
    pub pod: usize,
    pub pos: Vec2,
    pub y: f32,
    pub vel: Vec2,
    pub yaw: f32,
    pub phase: f32,
    pub cruise_speed: f32,
    pub alarm: f32,
    pub scale: f32,
    pub surface_pulse_cd: f32,
}

#[derive(Component)]
struct FishSlot(usize);

#[derive(Component)]
struct BedShadow;

#[derive(Resource)]
struct RiverEcosystem {
    boulder_mesh: Handle<Mesh>,
    reeds_mesh: Handle<Mesh>,
    lily_mesh: Handle<Mesh>,
    weed_mesh: Handle<Mesh>,
    materials: [Handle<RiverLifeMat>; 5],
    ripple_tex: Handle<Image>,
    patch: RipplePatch,
    last_wade_pos: Option<Vec2>,
    wade_energy: f32,
    wade_pulse_clock: f32,
    ambient_clock: f32,
    upload_elapsed: f32,
    last_ripple_info: Vec4,
    center_strip: Option<i32>,
    strips: HashMap<i32, RiverStrip>,
    pod_homes: [Vec2; POD_COUNT],
    fish: Vec<FishAgent>,
    surface: Handle<RiverSurface>,
}

// Deterministic per-strip LCG so river clusters are 100% world-locked.
struct Rng(u32);
impl Rng {
    fn from_strip(strip: i32) -> Self {
        let mut s = (strip as u32).wrapping_mul(0x9e37_79b9) ^ 0x51a7_3c19;
        s ^= s >> 16;
        s = s.wrapping_mul(0x7feb_352d);
        s ^= s >> 15;
        Self(s.max(1))
    }
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
}

#[inline]
fn wrap_angle(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI
}

/// Pure wading wake emitter: converts traveler position + velocity into shallow-water PDE
/// bow/V-wake impulses plus analytic shader parameters `(wade_contact, wade_state)`.
pub fn emit_wading_wake(
    wader_xz: Vec2,
    vel_xz: Vec2,
    last_wade_pos: &mut Option<Vec2>,
    wade_energy: &mut f32,
    wade_pulse_clock: &mut f32,
    dt: f32,
    impulses: &mut Vec<(Vec2, f32, f32)>,
) -> (bool, Vec4, Vec4) {
    let wade_h = terrain_height(wader_xz);
    let wade_pud = puddle_depth(wader_xz, wade_h);
    let wade_depth = (-wade_h).max(wade_pud).max(0.0);
    let wading = wade_h < 0.15 || wade_pud > 0.01;

    if !wading {
        *last_wade_pos = None;
        *wade_energy = (*wade_energy - dt * 1.4).max(0.0);
        *wade_pulse_clock = 0.0;
        return (false, Vec4::ZERO, Vec4::ZERO);
    }

    let step_delta = last_wade_pos.map_or(Vec2::ZERO, |prev| wader_xz - prev);
    let step_dist = step_delta.length();
    let eff_vel = if vel_xz.length_squared() > 0.04 {
        vel_xz
    } else if step_dist > 0.01 && dt > 1e-4 {
        step_delta / dt
    } else {
        Vec2::ZERO
    };
    let speed = eff_vel.length().min(10.0);
    let depth_scale = (wade_depth / 0.35).clamp(0.35, 1.25);

    let moved = last_wade_pos.is_none() || step_dist > 0.10 || speed > 0.35;
    *wade_pulse_clock += dt;

    if moved {
        *last_wade_pos = Some(wader_xz);
        let dir = eff_vel.normalize_or_zero();
        let boost = (1.0 + speed * 0.32).min(3.2) * depth_scale;
        // Central body displacement / bow wave
        let bow_pos = wader_xz + dir * 0.24;
        impulses.push((bow_pos, 2.35 * boost, 2.65));
        // Trailing Kelvin V-wake arm impulses flanking the legs/hips
        if dir.length_squared() > 0.5 && speed > 0.25 {
            let perp = Vec2::new(-dir.y, dir.x);
            let stern = wader_xz - dir * 0.36;
            impulses.push((stern + perp * 0.42, 1.55 * boost, 2.15));
            impulses.push((stern - perp * 0.42, 1.55 * boost, 2.15));
        }
        *wade_energy = (*wade_energy + (0.28 + speed * 0.22) * dt * 6.0).clamp(0.35, 1.25);
        *wade_pulse_clock = 0.0;
    } else if *wade_pulse_clock >= 0.42 {
        // Gentle concentric ankle rings while standing in the current
        *wade_pulse_clock -= 0.42;
        impulses.push((wader_xz, 0.85 * depth_scale, 2.1));
        *wade_energy = (*wade_energy).lerp(0.28, 0.35);
    } else {
        *wade_energy = (*wade_energy - dt * 0.45).max(0.20);
    }

    let wade_amt = smoothstep(0.0, 0.12, wade_depth).max(0.55);
    let wade_contact = Vec4::new(wader_xz.x, wader_xz.y, eff_vel.x, eff_vel.y);
    let wade_state = Vec4::new(wade_amt, wade_depth.clamp(0.0, 2.5), speed, *wade_energy);
    (true, wade_contact, wade_state)
}

/// Pure river-fish boids + current alignment + channel/boulder obstacle avoidance + player fleeing.
/// Returns world XZ positions of fish that triggered a surface ripple this step.
pub fn step_fish_school(
    fish: &mut [FishAgent],
    pod_homes: &[Vec2],
    obstacles: &[(Vec2, f32)],
    player_xz: Vec2,
    time: f32,
    dt: f32,
) -> Vec<Vec2> {
    let dt = dt.clamp(0.001, 0.05);
    let snapshot: Vec<FishAgent> = fish.to_vec();
    let mut surface_ripples = Vec::new();

    for (idx, f) in fish.iter_mut().enumerate() {
        let p = f.pos;
        f.surface_pulse_cd = (f.surface_pulse_cd - dt).max(0.0);

        // 1. Boids forces within the same pod
        let mut sep = Vec2::ZERO;
        let mut align = Vec2::ZERO;
        let mut coh = Vec2::ZERO;
        let mut sep_n = 0.0;
        let mut neigh_n = 0.0;
        for (j, other) in snapshot.iter().enumerate() {
            if j == idx || other.pod != f.pod {
                continue;
            }
            let d = p - other.pos;
            let d2 = d.length_squared();
            if d2 < 0.85 * 0.85 && d2 > 1e-5 {
                let dist = d2.sqrt();
                sep += (d / dist) * (0.85 - dist) / 0.85;
                sep_n += 1.0;
            }
            if d2 < 4.0 * 4.0 {
                align += other.vel.normalize_or_zero();
                coh += other.pos;
                neigh_n += 1.0;
            }
        }
        let mut steer = Vec2::ZERO;
        if sep_n > 0.0 {
            steer += sep * 2.05;
        }
        if neigh_n > 0.0 {
            steer += (align / neigh_n).normalize_or_zero() * 0.65;
            let center = coh / neigh_n;
            steer += (center - p).clamp_length_max(1.6) * 0.55;
        }

        // 2. Gentle wandering patrol around pod home + current-facing rheotaxis
        let home = pod_homes[f.pod % pod_homes.len()];
        let patrol = home
            + Vec2::new(
                (time * 0.26 + f.pod as f32 * 1.9).sin() * 1.6,
                (time * 0.21 + f.pod as f32 * 0.8).cos() * 2.4,
            );
        let to_home = patrol - p;
        let home_dist = to_home.length();
        if home_dist > 0.3 {
            let pull = if home_dist > 3.4 { 1.45 } else { 0.44 };
            steer += (to_home / home_dist) * pull;
        }
        let current = river_flow_dir(p.y);
        let mut local_current = current;
        for &(center, radius) in obstacles {
            if p.distance_squared(center) < 16.0 * radius * radius {
                local_current += rock_flow(p - center, radius, current).xy();
            }
        }
        let upstream = -local_current.normalize_or(current);
        let side_weave = Vec2::new(-upstream.y, upstream.x) * (time * 0.45 + f.phase).sin() * 0.36;
        steer += (upstream * 0.54 + side_weave) * (1.0 - f.alarm * 0.7);

        // 3. Player proximity darting / fleeing
        let away = p - player_xz;
        let player_dist = away.length();
        let instant_alarm = (1.0 - player_dist / 6.2).clamp(0.0, 1.0);
        if instant_alarm > f.alarm {
            f.alarm = instant_alarm;
        } else {
            f.alarm = (f.alarm - dt * 0.55).max(0.0);
        }
        if f.alarm > 0.02 {
            let flee_dir = if player_dist > 1e-3 {
                away / player_dist
            } else {
                upstream
            };
            steer += flee_dir * (2.65 * f.alarm);
        }

        // 4. River-channel depth containment (turn back toward deeper water before hitting shallow banks)
        let probe = 0.65;
        let bed_now = terrain_height(p);
        let hx =
            terrain_height(p + Vec2::new(probe, 0.0)) - terrain_height(p - Vec2::new(probe, 0.0));
        let hz =
            terrain_height(p + Vec2::new(0.0, probe)) - terrain_height(p - Vec2::new(0.0, probe));
        let deeper = Vec2::new(-hx, -hz).normalize_or_zero();
        if bed_now > -0.68 {
            let urgency = ((bed_now + 0.68) / 0.36).clamp(0.0, 2.2);
            let center_pull = Vec2::new(river_center(p.y) - p.x, 0.0).normalize_or_zero();
            let bank_avoid = (deeper * 0.65 + center_pull * 0.35).normalize_or_zero();
            steer += bank_avoid * (1.35 + 3.0 * urgency);
        }

        // 5. Smooth tangential obstacle avoidance around submerged/emergent boulders
        for &(bp, rad) in obstacles {
            let d = p - bp;
            let dist2 = d.length_squared();
            let avoid = rad + 0.95;
            if dist2 < avoid * avoid && dist2 > 1e-5 {
                let dist = dist2.sqrt();
                let n = d / dist;
                let sign = if f.phase.sin() >= 0.0 { 1.0 } else { -1.0 };
                let tang = Vec2::new(-n.y, n.x) * sign;
                let w = ((avoid - dist) / avoid).clamp(0.0, 1.0);
                steer += (n * 0.82 + tang * 0.58) * (1.05 + 2.8 * w);
            }
        }

        // 6. Smooth heading & velocity integration
        let target_speed = (f.cruise_speed + f.alarm * 1.95).clamp(0.35, 2.75);
        let desired_dir = steer.normalize_or_zero();
        if desired_dir.length_squared() > 0.01 {
            let desired_yaw = (-desired_dir.x).atan2(-desired_dir.y);
            let diff = wrap_angle(desired_yaw - f.yaw);
            let max_turn = (2.6 + f.alarm * 4.8) * dt;
            f.yaw = wrap_angle(f.yaw + diff.clamp(-max_turn, max_turn));
        }
        let fwd = Vec2::new(-f.yaw.sin(), -f.yaw.cos());
        let accel = 1.0 - (-dt * (4.2 + f.alarm * 4.5)).exp();
        f.vel = f.vel.lerp(fwd * target_speed, accel);
        let mut next_p = p + f.vel * dt;

        // 7. Hard safety keep-out from dry/shallow banks and river boulders
        let min_bed = -0.34;
        if terrain_height(next_p) > min_bed {
            let rx = river_center(next_p.y);
            let inward = Vec2::new((rx - next_p.x).signum(), 0.0);
            let fallback = if deeper.length_squared() > 0.01 {
                (deeper + inward * 0.5).normalize_or_zero()
            } else {
                inward
            };
            next_p = p + fallback * (target_speed * dt * 0.95);
            for _ in 0..4 {
                if terrain_height(next_p) <= min_bed {
                    break;
                }
                next_p.x = next_p.x.lerp(rx, 0.25);
            }
        }
        let fish_margin = 0.34 * f.scale.max(1.0);
        for &(bp, rad) in obstacles {
            let min_r = rad + fish_margin;
            let d = next_p - bp;
            let dist = d.length();
            if dist < min_r {
                let push = if dist > 1e-4 {
                    d / dist
                } else {
                    Vec2::new((river_center(next_p.y) - bp.x).signum().max(0.5), 0.0).normalize()
                };
                next_p = bp + push * min_r;
            }
        }
        // Re-verify channel depth after boulder push so fish always stay in deep water
        if terrain_height(next_p) > min_bed {
            let rx = river_center(next_p.y);
            next_p.x = next_p.x.lerp(rx, 0.35);
            for &(bp, rad) in obstacles {
                let min_r = rad + fish_margin;
                let d = next_p - bp;
                let dist = d.length();
                if dist < min_r {
                    let perp = Vec2::new(0.0, if f.phase.sin() >= 0.0 { 1.0 } else { -1.0 });
                    next_p = bp + perp * min_r;
                }
            }
        }

        let final_bed = terrain_height(next_p);
        // Strictly submerged: y <= -0.18 (and dorsal fin well below water surface)
        // and y >= terrain_height + 0.12 so fish never breach surface or clip into bed.
        let max_y = FISH_MAX_Y.min(-(0.084 * f.scale + 0.09));
        let floor = (final_bed + FISH_MIN_BED_CLEARANCE.max(0.10 * f.scale)).min(max_y);
        let depth =
            0.38 + 0.13 * f.phase.cos() + 0.08 * (time * 0.91 + f.phase).sin() + 0.42 * f.alarm;
        let target_y = (-depth).clamp(floor, max_y);
        f.pos = next_p;
        f.y = f.y.lerp(target_y, 1.0 - (-dt * 4.0).exp()).clamp(floor, max_y);

        if f.surface_pulse_cd <= 0.0
            && ((f.alarm > 0.35 && f.y > -0.36)
                || (f.y > -0.24 && (time * 0.91 + f.phase).sin() < -0.82))
        {
            surface_ripples.push(f.pos);
            f.surface_pulse_cd = if f.alarm > 0.35 { 0.45 } else { 2.0 };
        }
    }

    surface_ripples
}

fn field_texture(images: &mut Assets<Image>, size: usize) -> Handle<Image> {
    let pixels = vec![0u8; size * size * 8];
    let mut img = Image::new(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    images.add(img)
}

fn default_pod_homes(anchor_z: f32) -> [Vec2; POD_COUNT] {
    // Place 4 pods right along the clear foreground/midground river channel visible from river_bank_view
    let specs: [(f32, f32); POD_COUNT] = [
        (anchor_z + 7.5, -0.22),
        (anchor_z + 1.0, 0.14),
        (anchor_z - 8.5, -0.14),
        (anchor_z - 19.0, 0.20),
    ];
    std::array::from_fn(|i| {
        let (z, frac) = specs[i];
        let x = river_center(z) + river_half_width(z) * frac;
        Vec2::new(x, z)
    })
}

fn init(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<RiverLifeMat>>,
    mut water_mats: ResMut<Assets<DownsWaterMat>>,
    mut surfaces: ResMut<Assets<RiverSurface>>,
    trees: Res<woods::Woods>,
    mut camera: Single<&mut Transform, With<DownsCamera>>,
    wind: Res<wind::WindField>,
    state: Res<SceneState>,
) {
    let rock_tex = load_repeating(&assets, "rocks/boulder_01/textures/boulder_01_diff_1k.png");
    let ripple_tex = field_texture(&mut images, RIPPLE_N);
    let (_, bed) = water_mats
        .iter_mut()
        .next()
        .expect("river initialized in setup");
    bed.ripples = ripple_tex.clone();
    let surface = surfaces.add(RiverSurface {
        base: bed.clone(),
        extension: CurrentMap {
            field: field_texture(&mut images, FLOW_N),
            center: Vec2::splat(f32::INFINITY),
        },
    });
    commands.spawn((
        Name::new("River surface"),
        Mesh3d(meshes.add(build_unit_grid(136))),
        MeshMaterial3d(surface.clone()),
        bevy::camera::visibility::NoFrustumCulling,
        NotShadowCaster,
    ));
    if state.smoke && std::env::args().any(|arg| arg == "--river-close") {
        let z = -17.5;
        let x = river_center(z) - river_half_width(z) * 0.22;
        **camera =
            Transform::from_xyz(x + 1.35, 3.15, z + 3.1).looking_at(Vec3::new(x, -0.2, z), Vec3::Y);
    }

    if state.smoke && std::env::args().any(|arg| arg == "--river-rock") {
        **camera = Transform::from_xyz(-20.2, 2.9, -25.2)
            .looking_at(Vec3::new(-25.4, 0.0, -26.5), Vec3::Y);
    }

    if state.smoke && std::env::args().any(|arg| arg == "--puddle-close") {
        **camera = Transform::from_xyz(-54.0, 2.40, -3.5)
            .looking_at(Vec3::new(-54.0, 0.55, -6.0), Vec3::Y);
    }

    if state.smoke && std::env::args().any(|arg| arg == "--underwater") {
        let z = -22.0;
        let x = river_center(z) - 2.0;
        **camera = Transform::from_xyz(x, -0.85, z)
            .looking_at(Vec3::new(x - 1.5, -0.22, z - 8.5), Vec3::Y);
    }

    let mut make_mat = |kind: f32| {
        mats.add(RiverLifeMat {
            sun_kind: Vec4::new(0.68, 0.57, -0.55, kind),
            breeze: Vec4::ZERO,
            sky: Vec4::new(0.0, 0.0, 0.48, wind::WIND_SPAN),
            diffuse: rock_tex.clone(),
            shade: trees.shade.clone(),
            wind: wind.texture.clone(),
            clouds: state._clouds.clone(),
            daylight: 1.0,
        })
    };

    let materials = [
        make_mat(0.0), // boulders
        make_mat(1.0), // emergent reeds
        make_mat(2.0), // floating lily pads
        make_mat(3.0), // submerged water-weeds
        make_mat(4.0), // schooling fish
    ];

    let boulder_mesh = meshes.add(build_boulder_mesh());
    let reeds_mesh = meshes.add(build_reeds_mesh());
    let lily_mesh = meshes.add(build_lily_pads_mesh());
    let weed_mesh = meshes.add(build_water_weeds_mesh());
    let fish_mesh = meshes.add(build_fish_mesh());
    let shadow_mesh = meshes.add(Plane3d::default().mesh().size(0.24, 0.58));
    let shadow_mat = make_mat(5.0);

    // Spawn 4 schooling fish pods in the visible foreground/midground river pools
    let pod_homes = default_pod_homes(-25.0);
    let mut fish = Vec::with_capacity(POD_COUNT * FISH_PER_POD);
    for pod in 0..POD_COUNT {
        let home = pod_homes[pod];
        let upstream = -river_flow_dir(home.y);
        let base_yaw = (-upstream.x).atan2(-upstream.y);
        for k in 0..FISH_PER_POD {
            let phase = (pod as f32 * 2.13) + (k as f32 * 2.39996);
            let off = Vec2::from_angle(phase) * (0.55 + 0.42 * (k % 4) as f32);
            let mut pos = home + off;
            while terrain_height(pos) > -0.45 {
                pos.x = pos.x.lerp(river_center(pos.y), 0.35);
            }
            let bed = terrain_height(pos);
            let scale = 1.05 + 0.42 * (0.5 + 0.5 * (phase * 1.43).cos());
            let max_y = FISH_MAX_Y.min(-(0.084 * scale + 0.09));
            let floor = (bed + FISH_MIN_BED_CLEARANCE.max(0.10 * scale)).min(max_y);
            let y = (-0.28 - 0.08 * (k % 3) as f32).clamp(floor, max_y);
            let dir = Vec2::new(-base_yaw.sin(), -base_yaw.cos());
            let slot = fish.len();
            fish.push(FishAgent {
                pod,
                pos,
                y,
                vel: dir * 0.65,
                yaw: base_yaw + (phase.sin() * 0.25),
                phase,
                cruise_speed: 0.58 + 0.26 * (0.5 + 0.5 * phase.cos()),
                alarm: 0.0,
                scale,
                surface_pulse_cd: (k as f32) * 0.28,
            });
            commands.spawn((
                Name::new("Fish bed shadow"),
                BedShadow,
                FishSlot(slot),
                Mesh3d(shadow_mesh.clone()),
                MeshMaterial3d(shadow_mat.clone()),
                NotShadowCaster,
            ));
            commands.spawn((
                Name::new("River Fish"),
                FishSlot(slot),
                Mesh3d(fish_mesh.clone()),
                MeshMaterial3d(materials[4].clone()),
                Transform::from_xyz(pos.x, y, pos.y)
                    .with_rotation(Quat::from_rotation_y(base_yaw))
                    .with_scale(Vec3::splat(scale)),
                NotShadowCaster,
            ));
        }
    }

    commands.insert_resource(RiverEcosystem {
        boulder_mesh,
        reeds_mesh,
        lily_mesh,
        weed_mesh,
        materials,
        ripple_tex,
        patch: RipplePatch::default(),
        last_wade_pos: None,
        wade_energy: 0.0,
        wade_pulse_clock: 0.0,
        ambient_clock: 0.0,
        upload_elapsed: 0.0,
        last_ripple_info: Vec4::ZERO,
        center_strip: None,
        strips: HashMap::new(),
        pod_homes,
        fish,
        surface,
    });
}

fn spawn_strip(commands: &mut Commands, eco: &RiverEcosystem, strip_idx: i32) -> RiverStrip {
    let mut rng = Rng::from_strip(strip_idx);
    let z0 = strip_idx as f32 * STRIP_LEN;
    let mut entities = Vec::new();
    let mut boulders = Vec::new();

    // 1. Riverbank mossy boulder clusters along both shorelines (visible waterline + mossy crowns)
    for side in [-1.0f32, 1.0f32] {
        if rng.next() > 0.88 {
            continue;
        }
        let z = z0 + rng.range(1.2, STRIP_LEN - 1.2);
        let rx = river_center(z);
        let rw = river_half_width(z);
        let frac = rng.range(0.78, 1.02);
        let anchor = Vec2::new(rx + side * rw * frac, z);
        let base_h = terrain_height(anchor);
        if base_h > 0.55 || base_h < -1.45 {
            continue;
        }

        // Size so hero bank boulders rise solidly above the waterline (+0.35..+0.95 m)
        let hero_s = rng.range(1.45, 2.35);
        let hero_sy = (hero_s * rng.range(0.68, 0.92)).max((-base_h + 0.45) / 0.85);
        let hero_y = base_h - 0.14 * hero_sy;
        let sx = hero_s * rng.range(0.95, 1.24);
        let sz = hero_s * rng.range(0.88, 1.18);
        let hero_rad = sx.max(sz) * 0.64;
        entities.push(
            commands
                .spawn((
                    RiverStone { radius: hero_rad },
                    Mesh3d(eco.boulder_mesh.clone()),
                    MeshMaterial3d(eco.materials[0].clone()),
                    Transform::from_xyz(anchor.x, hero_y, anchor.y)
                        .with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)))
                        .with_scale(Vec3::new(sx, hero_sy, sz)),
                    NotShadowCaster,
                ))
                .id(),
        );
        let top_y = hero_y + 0.88 * hero_sy;
        if top_y > -0.45 && hero_y < 0.25 {
            boulders.push(RiverBoulder {
                pos: anchor,
                radius: hero_rad,
                emerg: ((top_y + 0.30) / 0.70).clamp(0.35, 1.0),
            });
        }

        // 2-3 companion mossy stones/cobbles hugging the hero boulder
        let comp_count = if rng.next() < 0.6 { 3 } else { 2 };
        for k in 0..comp_count {
            let ang = rng.range(0.0, TAU);
            let dist = hero_rad * rng.range(0.82, 1.75) + 0.32 * k as f32;
            let p = anchor + Vec2::from_angle(ang) * dist;
            let h = terrain_height(p);
            if h > 0.62 || h < -1.55 {
                continue;
            }
            let s = hero_s * rng.range(0.38, 0.68);
            let sy = s * rng.range(0.60, 0.85);
            let y = h - 0.12 * sy;
            let comp_rad = (s * 1.12) * 0.64;
            entities.push(
                commands
                    .spawn((
                        RiverStone { radius: comp_rad },
                        Mesh3d(eco.boulder_mesh.clone()),
                        MeshMaterial3d(eco.materials[0].clone()),
                        Transform::from_xyz(p.x, y, p.y)
                            .with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)))
                            .with_scale(Vec3::new(s * 1.12, sy, s * 0.94)),
                        NotShadowCaster,
                    ))
                    .id(),
            );
            let c_top = y + 0.88 * sy;
            if c_top > -0.25 && y < 0.18 && s > 0.65 {
                boulders.push(RiverBoulder {
                    pos: p,
                    radius: s * 0.62,
                    emerg: ((c_top + 0.25) / 0.60).clamp(0.25, 0.95),
                });
            }
        }
    }

    // 2. Shallow off-center riffle boulder outcrops (keep center sightline open!)
    if rng.next() < 0.62 {
        let side = if strip_idx % 2 == 0 { 1.0 } else { -1.0 };
        let z = z0 + rng.range(2.2, STRIP_LEN - 2.2);
        let rx = river_center(z);
        let rw = river_half_width(z);
        let frac = rng.range(0.45, 0.72);
        let p = Vec2::new(rx + side * rw * frac, z);
        let bed = terrain_height(p);
        if bed < -0.35 && bed > -2.35 {
            let desired_h = (-bed + rng.range(0.32, 0.65)).clamp(1.25, 2.75);
            let sy = desired_h / 0.86;
            let sx = sy * rng.range(1.05, 1.38);
            let sz = sy * rng.range(0.92, 1.24);
            let y = bed - 0.18;
            let rad = sx.max(sz) * 0.60;
            entities.push(
                commands
                    .spawn((
                        RiverStone { radius: rad },
                        Mesh3d(eco.boulder_mesh.clone()),
                        MeshMaterial3d(eco.materials[0].clone()),
                        Transform::from_xyz(p.x, y, p.y)
                            .with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)))
                            .with_scale(Vec3::new(sx, sy, sz)),
                        NotShadowCaster,
                    ))
                    .id(),
            );
            boulders.push(RiverBoulder {
                pos: p,
                radius: rad,
                emerg: 1.0,
            });
            // Downstream companion stone in the riffle shadow
            let flow = river_flow_dir(z);
            let sub_p = p + flow * (rad + 0.75) + Vec2::new(-flow.y, flow.x) * rng.range(-0.6, 0.6);
            let sub_bed = terrain_height(sub_p);
            if sub_bed < -0.25 {
                let ss = rng.range(0.95, 1.45);
                let ssy = (-sub_bed + rng.range(0.08, 0.28)).clamp(0.75, 1.85) / 0.86;
                let top = sub_bed - 0.14 + 0.88 * ssy;
                if top > -0.2 {
                    boulders.push(RiverBoulder {
                        pos: sub_p,
                        radius: ss * 0.44,
                        emerg: smoothstep(-0.2, 0.18, top),
                    });
                }
                entities.push(
                    commands
                        .spawn((
                            RiverStone {
                                radius: (ss * 1.15) * 0.62,
                            },
                            Mesh3d(eco.boulder_mesh.clone()),
                            MeshMaterial3d(eco.materials[0].clone()),
                            Transform::from_xyz(sub_p.x, sub_bed - 0.14, sub_p.y)
                                .with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)))
                                .with_scale(Vec3::new(ss * 1.15, ssy, ss)),
                            NotShadowCaster,
                        ))
                        .id(),
                );
            }
        }
    }

    // 3. Emergent bank reeds & cattails tucked along shallow curves
    for side in [-1.0f32, 1.0f32] {
        let clumps = if rng.next() < 0.72 { 3 } else { 2 };
        for _ in 0..clumps {
            let z = z0 + rng.range(0.8, STRIP_LEN - 0.8);
            let rx = river_center(z);
            let rw = river_half_width(z);
            let frac = rng.range(0.82, 1.04);
            let p = Vec2::new(rx + side * rw * frac, z);
            let h = terrain_height(p);
            if !(-0.48..=0.30).contains(&h) {
                continue;
            }
            let s = rng.range(0.95, 1.48);
            entities.push(
                commands
                    .spawn((
                        Mesh3d(eco.reeds_mesh.clone()),
                        MeshMaterial3d(eco.materials[1].clone()),
                        Transform::from_xyz(p.x, h - 0.05, p.y)
                            .with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)))
                            .with_scale(Vec3::new(s, s * rng.range(0.92, 1.24), s)),
                        NotShadowCaster,
                    ))
                    .id(),
            );
        }
    }

    // 4. Floating lily pads & creamy water-lily blossoms in calm shallow inside margins
    for side in [-1.0f32, 1.0f32] {
        if rng.next() > 0.86 {
            continue;
        }
        let z = z0 + rng.range(1.4, STRIP_LEN - 1.4);
        let rx = river_center(z);
        let rw = river_half_width(z);
        let frac = rng.range(0.56, 0.84);
        let p = Vec2::new(rx + side * rw * frac, z);
        let h = terrain_height(p);
        if !(-1.85..=-0.16).contains(&h) {
            continue;
        }
        if boulders.iter().any(|b| b.pos.distance(p) < b.radius + 0.65) {
            continue;
        }
        let s = rng.range(1.35, 2.05);
        entities.push(
            commands
                .spawn((
                    Mesh3d(eco.lily_mesh.clone()),
                    MeshMaterial3d(eco.materials[2].clone()),
                    Transform::from_xyz(p.x, 0.0, p.y)
                        .with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)))
                        .with_scale(Vec3::splat(s)),
                    NotShadowCaster,
                ))
                .id(),
        );
    }

    // 5. Submerged swaying water-weeds trailing downstream on the shallow riverbed
    for _ in 0..4 {
        let side = if rng.next() < 0.5 { -1.0 } else { 1.0 };
        let z = z0 + rng.range(0.6, STRIP_LEN - 0.6);
        let rx = river_center(z);
        let rw = river_half_width(z);
        let frac = rng.range(0.28, 0.82);
        let p = Vec2::new(rx + side * rw * frac, z);
        let h = terrain_height(p);
        if !(-1.85..=-0.24).contains(&h) {
            continue;
        }
        let flow = river_flow_dir(z);
        let yaw = flow.x.atan2(flow.y);
        let s = rng.range(1.05, 1.65);
        entities.push(
            commands
                .spawn((
                    Mesh3d(eco.weed_mesh.clone()),
                    MeshMaterial3d(eco.materials[3].clone()),
                    Transform::from_xyz(p.x, h + 0.02, p.y)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::new(s, s * rng.range(0.85, 1.25), s)),
                    NotShadowCaster,
                ))
                .id(),
        );
    }

    RiverStrip { entities, boulders }
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut commands: Commands,
    time: Res<Time>,
    state: Res<SceneState>,
    wind: Res<wind::WindField>,
    view: Res<player::View>,
    cam: Single<&Transform, With<DownsCamera>>,
    mut eco: ResMut<RiverEcosystem>,
    mut mats: ResMut<Assets<RiverLifeMat>>,
    mut water_mats: ResMut<Assets<DownsWaterMat>>,
    mut images: ResMut<Assets<Image>>,
    mut surfaces: ResMut<Assets<RiverSurface>>,
    mut fish_q: Query<(&FishSlot, Has<BedShadow>, &mut Transform), Without<DownsCamera>>,
) {
    let dt = time.delta_secs().min(0.05);
    let cam_pos = cam.translation;
    let cam_xz = cam_pos.xz();

    // 1. Sync shared lighting / wind / sky uniforms on all RiverLifeMat variants
    let tod = state.time_of_day();
    let sun = tod.light_dir;
    let cover = 0.47 + 0.06 * (wind.time * 0.025).sin();
    let breeze = Vec4::new(wind.center.x, wind.center.y, wind.time, wind.strength);
    let sky = Vec4::new(state.drift.x, state.drift.y, cover, wind::WIND_SPAN);
    for (_, m) in mats.iter_mut() {
        m.sun_kind = sun.extend(m.sun_kind.w);
        m.daylight = tod.day;
        m.breeze = breeze;
        m.sky = sky;
    }

    // 2. Stream deterministic world-locked river strips along Z around the camera
    let cur_strip = (cam_xz.y / STRIP_LEN).floor() as i32;
    if eco.center_strip != Some(cur_strip) {
        eco.center_strip = Some(cur_strip);
        let lo = cur_strip - STRIP_RADIUS;
        let hi = cur_strip + STRIP_RADIUS;
        let mut drop_keys = Vec::new();
        for (&k, strip) in &eco.strips {
            if k < lo || k > hi {
                for &e in &strip.entities {
                    commands.entity(e).despawn();
                }
                drop_keys.push(k);
            }
        }
        for k in drop_keys {
            eco.strips.remove(&k);
        }
        for k in lo..=hi {
            if !eco.strips.contains_key(&k) {
                let strip = spawn_strip(&mut commands, &eco, k);
                eco.strips.insert(k, strip);
            }
        }
    }

    // Collect active boulder colliders once per frame
    let mut all_boulders: Vec<RiverBoulder> = Vec::with_capacity(64);
    for i in cur_strip - STRIP_RADIUS..=cur_strip + STRIP_RADIUS {
        all_boulders.extend_from_slice(&eco.strips[&i].boulders);
    }
    let boulder_colliders: Vec<(Vec2, f32)> =
        all_boulders.iter().map(|b| (b.pos, b.radius)).collect();

    // 3. Relocate fish pods smoothly if camera walks far along the river
    let anchor_z = cam_xz.y - 17.0;
    let avg_pod_z: f32 = eco.pod_homes.iter().map(|h| h.y).sum::<f32>() / POD_COUNT as f32;
    if (avg_pod_z - anchor_z).abs() > 42.0 {
        let new_homes = default_pod_homes(anchor_z);
        eco.pod_homes = new_homes;
        for f in &mut eco.fish {
            let home = new_homes[f.pod];
            let off = Vec2::from_angle(f.phase) * 0.9;
            let mut pos = home + off;
            while terrain_height(pos) > -0.45 {
                pos.x = pos.x.lerp(river_center(pos.y), 0.35);
            }
            for &(bp, rad) in &boulder_colliders {
                let min_r = rad + 0.34 * f.scale.max(1.0);
                let d = pos - bp;
                if d.length() < min_r {
                    pos = bp + d.normalize_or(Vec2::X) * min_r;
                }
            }
            let bed = terrain_height(pos);
            let max_y = FISH_MAX_Y.min(-(0.084 * f.scale + 0.09));
            let floor = (bed + FISH_MIN_BED_CLEARANCE.max(0.10 * f.scale)).min(max_y);
            f.pos = pos;
            f.y = (-0.30_f32).clamp(floor, max_y);
        }
    }

    // 4. Step boids schooling fish & collect surface ripple triggers
    let contact = view.contact(cam_xz);
    let wader_xz = contact.xy();
    let wader_vel = contact.zw();
    let pod_homes = eco.pod_homes;
    let fish_ripples = step_fish_school(
        &mut eco.fish,
        &pod_homes,
        &boulder_colliders,
        wader_xz,
        wind.time,
        dt,
    );
    for (slot, shadow, mut tr) in &mut fish_q {
        let f = eco.fish[slot.0];
        tr.translation = Vec3::new(f.pos.x, f.y, f.pos.y);
        tr.rotation = Quat::from_rotation_y(f.yaw);
        tr.scale = Vec3::splat(f.scale);
        if shadow {
            tr.translation = shadow_hit(f, sun);
        }
    }

    // 5. Step 32x32 shallow-water wave/ripple simulation + strong character wading wakes
    let mut impulses: Vec<(Vec2, f32, f32)> = Vec::new();
    let mut last_wade = eco.last_wade_pos;
    let mut wade_energy = eco.wade_energy;
    let mut wade_clock = eco.wade_pulse_clock;
    let (wading, wade_contact, wade_state) = emit_wading_wake(
        wader_xz,
        wader_vel,
        &mut last_wade,
        &mut wade_energy,
        &mut wade_clock,
        dt,
        &mut impulses,
    );
    eco.last_wade_pos = last_wade;
    eco.wade_energy = wade_energy;
    eco.wade_pulse_clock = wade_clock;

    let fwd_xz = cam.forward().as_vec3().xz().normalize_or_zero();
    let patch_center = if wading {
        wader_xz
    } else {
        let probe = cam_xz + fwd_xz * 16.0;
        let rx = river_center(probe.y);
        let rw = river_half_width(probe.y);
        let clamped_x = probe.x.clamp(rx - rw * 0.82, rx + rw * 0.82);
        if (probe.x - rx).abs() < rw + 16.0 {
            Vec2::new(clamped_x, probe.y)
        } else {
            cam_xz
        }
    };

    eco.ambient_clock += dt;
    if eco.ambient_clock >= 0.22 {
        eco.ambient_clock -= 0.22;
        let half_span = RIPPLE_N as f32 * RIPPLE_CELL * 0.45;
        for b in &all_boulders {
            let rel = (b.pos - patch_center).abs();
            if rel.x < half_span && rel.y < half_span {
                let flow = river_flow_dir(b.pos.y);
                let hit_pt = b.pos - flow * (b.radius + 0.08);
                let pulse = 0.24 + 0.12 * (wind.time * 3.7 + b.pos.x).sin();
                impulses.push((hit_pt, pulse * b.emerg, 1.65));
            }
        }
    }

    for fp in fish_ripples {
        impulses.push((fp, 0.62, 1.9));
    }

    // Accumulate wall time between uploads so a 30 Hz texture refresh still
    // advances the wave equation by two 60 Hz steps.
    eco.upload_elapsed += dt;
    let ripple_tex_handle = eco.ripple_tex.clone();
    if eco.upload_elapsed >= 1.0 / 30.0 || !impulses.is_empty() {
        let step_dt = std::mem::take(&mut eco.upload_elapsed);
        if let Some(pixels) = images
            .get_mut(&ripple_tex_handle)
            .and_then(|img| img.data.as_mut())
        {
            eco.last_ripple_info = eco.patch.advance_and_pack(
                patch_center,
                &boulder_colliders,
                &impulses,
                step_dt,
                pixels,
            );
        }
    }

    let surface = surfaces.get_mut(&eco.surface).unwrap();
    surface
        .extension
        .refresh(cam_xz, &all_boulders, &mut images);
    for (_, bed) in water_mats.iter_mut() {
        bed.ripple_info = eco.last_ripple_info;
        bed.boulders[0] = wade_contact;
        bed.boulders[1] = wade_state;
        surface.base.clone_from(bed);
    }
}

// Refract the incident sunlight into water, then intersect the sloping bed.
fn shadow_hit(fish: FishAgent, sun: Vec3) -> Vec3 {
    let horizontal = -sun.xz() / 1.333;
    let slope = horizontal / (1.0 - horizontal.length_squared()).sqrt();
    let mut hit = fish.pos;
    for _ in 0..3 {
        hit = fish.pos + slope * (fish.y - terrain_height(hit)).max(0.0);
    }
    Vec3::new(hit.x, terrain_height(hit) + 0.035, hit.y)
}

// ============================================================================
// Procedural meshes (all share POSITION, NORMAL, UV_0 to match stone.gltf)
// ============================================================================

#[derive(Default)]
struct MeshBuilder {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl MeshBuilder {
    fn push(&mut self, p: Vec3, n: Vec3, uv: [f32; 2]) -> u32 {
        let i = self.pos.len() as u32;
        self.pos.push(p.to_array());
        self.nor.push(n.normalize_or_zero().to_array());
        self.uv.push(uv);
        i
    }
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend([a, b, c]);
    }
    fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Watertight, manifold, river-worn boulder mesh (subdiv-3 icosphere = 642 verts, 1280 tris).
/// Matches `stone.gltf`'s vertical/radial footprint (`y in [-0.06, 0.88]`, XZ radius ~0.64)
/// while guaranteeing zero non-manifold folds, zero hollow top caps, and smooth outward normals.
pub(crate) fn build_boulder_mesh() -> Mesh {
    let phi = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let mut dirs: Vec<Vec3> = vec![
        Vec3::new(-1.0, phi, 0.0),
        Vec3::new(1.0, phi, 0.0),
        Vec3::new(-1.0, -phi, 0.0),
        Vec3::new(1.0, -phi, 0.0),
        Vec3::new(0.0, -1.0, phi),
        Vec3::new(0.0, 1.0, phi),
        Vec3::new(0.0, -1.0, -phi),
        Vec3::new(0.0, 1.0, -phi),
        Vec3::new(phi, 0.0, -1.0),
        Vec3::new(phi, 0.0, 1.0),
        Vec3::new(-phi, 0.0, -1.0),
        Vec3::new(-phi, 0.0, 1.0),
    ]
    .into_iter()
    .map(Vec3::normalize)
    .collect();

    let mut tris: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];

    for _ in 0..3 {
        let mut midpoints: HashMap<(u32, u32), u32> = HashMap::new();
        let mut next = Vec::with_capacity(tris.len() * 4);
        let mut midpoint = |a: u32, b: u32, dirs: &mut Vec<Vec3>| -> u32 {
            let key = if a < b { (a, b) } else { (b, a) };
            *midpoints.entry(key).or_insert_with(|| {
                let id = dirs.len() as u32;
                dirs.push((dirs[a as usize] + dirs[b as usize]).normalize());
                id
            })
        };
        for [a, b, c] in tris {
            let ab = midpoint(a, b, &mut dirs);
            let bc = midpoint(b, c, &mut dirs);
            let ca = midpoint(c, a, &mut dirs);
            next.push([a, ab, ca]);
            next.push([b, bc, ab]);
            next.push([c, ca, bc]);
            next.push([ab, bc, ca]);
        }
        tris = next;
    }

    // Natural sculpted river-worn limestone boulder (broad asymmetric faces + subtle rocky ridges)
    let mut positions: Vec<Vec3> = Vec::with_capacity(dirs.len());
    for d in &dirs {
        let lobe1 = 0.14 * (d.x * 2.1 + d.z * 1.5).sin() * (d.y * 1.9 + 0.5).cos();
        let lobe2 = 0.10 * (d.z * 2.8 - d.x * 1.9 + 0.8).sin();
        let ridge = 0.068 * (d.x * 4.3 + d.y * 3.1 - d.z * 3.4).cos();
        let facet = 0.042 * (d.x * 5.7 - d.y * 4.4 + d.z * 4.9).sin();
        let strata = 0.036 * (d.y * 7.2 + d.x * 1.8 - d.z * 1.3).sin();
        let r = 1.0 + lobe1 + lobe2 + ridge + facet + strata;

        // Slightly flattened weathered crown and broader seated river base
        let mut p = *d * r;
        if p.y < 0.0 {
            p.y *= 0.80;
        } else {
            let crown_flat = 1.0 - 0.14 * p.y * p.y;
            p.y *= 0.92 * crown_flat;
        }
        p.x *= 0.62;
        p.z *= 0.67;
        p.y = p.y * 0.50 + 0.40;
        positions.push(p);
    }

    // Ensure every triangle is wound outward from the boulder centroid
    let centroid = positions.iter().copied().sum::<Vec3>() / positions.len() as f32;
    for tri in &mut tris {
        let a = positions[tri[0] as usize];
        let b = positions[tri[1] as usize];
        let c = positions[tri[2] as usize];
        let fc = (a + b + c) / 3.0;
        let fnor = (b - a).cross(c - a);
        if fnor.dot(fc - centroid) < 0.0 {
            tri.swap(1, 2);
        }
    }

    // Compute smooth area-weighted outward vertex normals
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for &[a, b, c] in &tris {
        let pa = positions[a as usize];
        let pb = positions[b as usize];
        let pc = positions[c as usize];
        let fnor = (pb - pa).cross(pc - pa);
        normals[a as usize] += fnor;
        normals[b as usize] += fnor;
        normals[c as usize] += fnor;
    }

    let mut pos_out = Vec::with_capacity(positions.len());
    let mut nor_out = Vec::with_capacity(positions.len());
    let mut uv_out = Vec::with_capacity(positions.len());
    for (p, n) in positions.into_iter().zip(normals) {
        let radial = (p - centroid).normalize_or(Vec3::Y);
        let smooth_n = n.normalize_or(radial);
        let final_n = if smooth_n.dot(radial) < 0.1 {
            radial
        } else {
            smooth_n
        };
        pos_out.push(p.to_array());
        nor_out.push(final_n.to_array());
        uv_out.push([p.x * 0.5 + 0.5, p.z * 0.5 + 0.5]);
    }
    let idx_out: Vec<u32> = tris.into_iter().flatten().collect();

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos_out)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor_out)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv_out)
    .with_inserted_indices(Indices::U32(idx_out))
}

/// Emergent riverbank reed & sedge clump (14 slender arched blades + 2 cattail seed heads).
/// `uv.x >= 0`: green blade, `uv.x < 0`: velvety brown cattail head. `uv.y`: height [0..1] for wind sway.
fn build_reeds_mesh() -> Mesh {
    let mut b = MeshBuilder::default();
    let mut rng = Rng(42071);

    for i in 0..14 {
        let ang = (i as f32 / 14.0) * TAU + rng.range(-0.18, 0.18);
        let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let base = dir * rng.range(0.03, 0.28);
        let height = rng.range(0.95, 1.55);
        let arch = rng.range(0.22, 0.52);
        let width = rng.range(0.026, 0.040);
        let segs = 4usize;

        let mut prev_l = 0;
        let mut prev_r = 0;
        for s in 0..=segs {
            let t = s as f32 / segs as f32;
            let w = width * (1.0 - t * 0.88);
            let center = base + dir * (arch * t * t) + Vec3::Y * (height * (t - 0.12 * t * t * t));
            let n = (Vec3::Y * 0.45 + dir * 0.55 + side * 0.12).normalize();
            if s < segs {
                let il = b.push(center - side * w, n, [0.0, t]);
                let ir = b.push(center + side * w, n, [1.0, t]);
                if s > 0 {
                    b.tri(prev_l, ir, il);
                    b.tri(prev_l, prev_r, ir);
                }
                prev_l = il;
                prev_r = ir;
            } else {
                let tip = b.push(center, n, [0.5, 1.0]);
                b.tri(prev_l, prev_r, tip);
            }
        }
    }

    for k in 0..2 {
        let ang = k as f32 * 2.8 + 0.6;
        let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let root = dir * 0.12;
        let stalk_h = 1.42 + k as f32 * 0.20;
        let lean = dir * 0.18;

        let stalk_top = root + lean + Vec3::Y * stalk_h;
        let head_bot = root + lean * 0.78 + Vec3::Y * (stalk_h * 0.74);
        let head_top = root + lean * 0.94 + Vec3::Y * (stalk_h * 0.92);
        let r_s = 0.009;
        let r_h = 0.026;

        for f in 0..4 {
            let a0 = (f as f32 / 4.0) * TAU;
            let a1 = ((f + 1) as f32 / 4.0) * TAU;
            let n0 = dir * a0.cos() + side * a0.sin();
            let n1 = dir * a1.cos() + side * a1.sin();

            let v0 = b.push(root + n0 * r_s, n0, [0.3, 0.0]);
            let v1 = b.push(root + n1 * r_s, n1, [0.7, 0.0]);
            let v2 = b.push(stalk_top + n0 * (r_s * 0.5), n0, [0.3, 1.0]);
            let v3 = b.push(stalk_top + n1 * (r_s * 0.5), n1, [0.7, 1.0]);
            b.tri(v0, v1, v3);
            b.tri(v0, v3, v2);

            let h0 = b.push(head_bot + n0 * r_h, n0, [-1.0, 0.76]);
            let h1 = b.push(head_bot + n1 * r_h, n1, [-1.0, 0.76]);
            let h2 = b.push(head_top + n0 * r_h, n0, [-1.0, 0.92]);
            let h3 = b.push(head_top + n1 * r_h, n1, [-1.0, 0.92]);
            b.tri(h0, h1, h3);
            b.tri(h0, h3, h2);
        }
    }

    b.finish()
}

/// Floating lily pad cluster (6 notched circular leaves + 1 water-lily blossom).
fn build_lily_pads_mesh() -> Mesh {
    let mut b = MeshBuilder::default();
    let pads: [(Vec2, f32, f32); 6] = [
        (Vec2::new(0.0, 0.0), 0.32, 0.4),
        (Vec2::new(0.56, 0.28), 0.27, 2.1),
        (Vec2::new(-0.46, 0.40), 0.29, 4.0),
        (Vec2::new(0.26, -0.52), 0.24, 5.2),
        (Vec2::new(-0.52, -0.32), 0.22, 1.3),
        (Vec2::new(0.68, -0.24), 0.20, 3.3),
    ];

    for (center, radius, rot) in pads {
        let c_idx = b.push(Vec3::new(center.x, 0.0, center.y), Vec3::Y, [0.0, 0.5]);
        let segs = 9usize;
        let arc = TAU * 0.88;
        let mut ring = Vec::with_capacity(segs + 1);
        for s in 0..=segs {
            let f = s as f32 / segs as f32;
            let ang = rot + f * arc;
            let r = radius * (0.94 + 0.08 * (ang * 3.0).sin());
            let px = center.x + ang.cos() * r;
            let pz = center.y + ang.sin() * r;
            let n = Vec3::new(-ang.cos() * 0.14, 1.0, -ang.sin() * 0.14).normalize();
            ring.push(b.push(Vec3::new(px, 0.014, pz), n, [1.0, f]));
        }
        for s in 0..segs {
            b.tri(c_idx, ring[s], ring[s + 1]);
        }
    }

    // Creamy-white water-lily blossom nestled on the main pad
    let fc = Vec3::new(0.20, 0.018, 0.08);
    for p in 0..6 {
        let ang = (p as f32 / 6.0) * TAU + 0.3;
        let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let n = (Vec3::Y * 0.78 + dir * 0.38).normalize();
        let v0 = b.push(fc + dir * 0.012, n, [-1.0, 0.2]);
        let v1 = b.push(
            fc + dir * 0.075 - side * 0.032 + Vec3::Y * 0.032,
            n,
            [-1.0, 0.6],
        );
        let v2 = b.push(
            fc + dir * 0.075 + side * 0.032 + Vec3::Y * 0.032,
            n,
            [-1.0, 0.6],
        );
        let v3 = b.push(fc + dir * 0.130 + Vec3::Y * 0.062, n, [-1.0, 1.0]);
        b.tri(v0, v1, v2);
        b.tri(v1, v3, v2);
    }
    let g_top = b.push(fc + Vec3::Y * 0.048, Vec3::Y, [-1.0, -1.0]);
    for p in 0..5 {
        let a0 = (p as f32 / 5.0) * TAU;
        let a1 = ((p + 1) as f32 / 5.0) * TAU;
        let v0 = b.push(
            fc + Vec3::new(a0.cos() * 0.030, 0.020, a0.sin() * 0.030),
            Vec3::Y,
            [-1.0, -1.0],
        );
        let v1 = b.push(
            fc + Vec3::new(a1.cos() * 0.030, 0.020, a1.sin() * 0.030),
            Vec3::Y,
            [-1.0, -1.0],
        );
        b.tri(g_top, v0, v1);
    }

    b.finish()
}

/// Submerged streaming water-weed ribbons trailing along +Z (downstream).
fn build_water_weeds_mesh() -> Mesh {
    let mut b = MeshBuilder::default();
    let mut rng = Rng(91337);

    for i in 0..6 {
        let spread_x = (i as f32 - 2.5) * 0.14 + rng.range(-0.05, 0.05);
        let length = rng.range(1.15, 2.05);
        let lift = rng.range(0.18, 0.42);
        let width = rng.range(0.075, 0.125);
        let segs = 6usize;

        let mut prev_l = 0;
        let mut prev_r = 0;
        for s in 0..=segs {
            let t = s as f32 / segs as f32;
            let z = t * length;
            let x = spread_x * (0.4 + 0.9 * t) + (t * 4.2 + i as f32 * 1.3).sin() * 0.10 * t;
            let y = lift * t.sqrt() * (1.0 - 0.15 * t);
            let w = width * (1.0 - t * 0.80);
            let n = Vec3::new(0.0, 1.0, -0.15).normalize();
            if s < segs {
                let il = b.push(Vec3::new(x - w, y, z), n, [0.0, t]);
                let ir = b.push(Vec3::new(x + w, y, z), n, [1.0, t]);
                if s > 0 {
                    b.tri(prev_l, il, ir);
                    b.tri(prev_l, ir, prev_r);
                }
                prev_l = il;
                prev_r = ir;
            } else {
                let tip = b.push(Vec3::new(x, y, z), n, [0.5, 1.0]);
                b.tri(prev_l, tip, prev_r);
            }
        }
    }

    b.finish()
}

/// Streamlined river trout / chub (~38 cm long at scale 1.0, nose at -Z, tail fork at +Z).
fn build_fish_mesh() -> Mesh {
    let mut b = MeshBuilder::default();

    let rings: [(f32, f32, f32, f32, f32); 7] = [
        (-0.195, 0.005, 0.008, 0.002, 0.00),
        (-0.140, 0.027, 0.034, 0.003, 0.16),
        (-0.060, 0.038, 0.048, 0.004, 0.36),
        (0.022, 0.031, 0.042, 0.002, 0.57),
        (0.095, 0.018, 0.027, 0.001, 0.76),
        (0.145, 0.008, 0.015, 0.000, 0.89),
        (0.165, 0.004, 0.011, 0.000, 0.94),
    ];
    let sides = 8usize;
    let mut ring_verts: Vec<Vec<u32>> = Vec::with_capacity(rings.len());

    for &(z, rx, ry, yc, ux) in &rings {
        let mut rv = Vec::with_capacity(sides);
        for s in 0..sides {
            let ang = (s as f32 / sides as f32) * TAU;
            let cx = ang.sin();
            let cy = ang.cos();
            let p = Vec3::new(cx * rx, yc + cy * ry, z);
            let n = Vec3::new(cx / rx.max(0.005), cy / ry.max(0.005), 0.0).normalize();
            let uy = (cy * 0.5 + 0.5).clamp(0.0, 1.0);
            rv.push(b.push(p, n, [ux, uy]));
        }
        ring_verts.push(rv);
    }

    for r in 0..rings.len() - 1 {
        for s in 0..sides {
            let s1 = (s + 1) % sides;
            let a = ring_verts[r][s];
            let a1 = ring_verts[r][s1];
            let c = ring_verts[r + 1][s];
            let c1 = ring_verts[r + 1][s1];
            b.tri(a, c, a1);
            b.tri(a1, c, c1);
        }
    }

    let nose = b.push(Vec3::new(0.0, 0.002, -0.208), Vec3::NEG_Z, [0.0, 0.5]);
    for s in 0..sides {
        let s1 = (s + 1) % sides;
        b.tri(nose, ring_verts[0][s], ring_verts[0][s1]);
    }

    // Forked caudal fin
    let t_root = b.push(Vec3::new(0.0, 0.0, 0.158), Vec3::X, [0.92, -1.0]);
    let t_top = b.push(Vec3::new(0.0, 0.056, 0.238), Vec3::X, [1.0, -1.0]);
    let t_mid = b.push(Vec3::new(0.0, 0.0, 0.202), Vec3::X, [0.97, -1.0]);
    let t_bot = b.push(Vec3::new(0.0, -0.052, 0.236), Vec3::X, [1.0, -1.0]);
    b.tri(t_root, t_top, t_mid);
    b.tri(t_root, t_mid, t_bot);

    // Dorsal fin
    let d0 = b.push(Vec3::new(0.0, 0.046, -0.048), Vec3::X, [0.40, -1.0]);
    let d1 = b.push(Vec3::new(0.0, 0.084, 0.004), Vec3::X, [0.52, -1.0]);
    let d2 = b.push(Vec3::new(0.0, 0.040, 0.054), Vec3::X, [0.64, -1.0]);
    b.tri(d0, d1, d2);

    // Paired pectoral fins
    for side in [-1.0f32, 1.0f32] {
        let p0 = b.push(
            Vec3::new(side * 0.030, -0.015, -0.080),
            Vec3::Y,
            [0.30, -1.0],
        );
        let p1 = b.push(
            Vec3::new(side * 0.082, -0.030, -0.015),
            Vec3::Y,
            [0.46, -1.0],
        );
        let p2 = b.push(
            Vec3::new(side * 0.025, -0.022, -0.018),
            Vec3::Y,
            [0.44, -1.0],
        );
        b.tri(p0, p1, p2);
    }

    b.finish()
}

// ============================================================================
// Unit tests: shallow-water damping/bank blocking + fish channel/obstacle avoidance
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doublet_stagnates_accelerates_turns_and_sheds_downstream() {
        let flow = Vec2::Y;
        let sample = |offset| rock_flow(offset, 1.0, flow);
        let velocity = |offset| flow + sample(offset).xy();
        assert!(velocity(-flow).length() < 1e-5);
        assert!((velocity(Vec2::X) - flow * 2.0).length() < 1e-5);
        for i in 0..24 {
            let n = Vec2::from_angle(TAU * i as f32 / 24.0);
            assert!(velocity(n).dot(n).abs() < 1e-5);
        }
        assert!(velocity(Vec2::new(1.0, -1.0)).x > 0.4);
        assert!(velocity(Vec2::new(1.0, 1.0)).x < -0.4);
        assert!(sample(-flow).z > 0.9 && sample(flow).z == 0.0);
        assert!(sample(flow * 2.0).w > 0.8 && sample(-flow * 2.0).w == 0.0);
        assert_eq!(sample(flow * 6.0), Vec4::ZERO);
        assert!(sample(Vec2::ZERO).is_finite());
    }

    #[test]
    fn current_map_recenters_without_moving_rock_flow() {
        let mut images = Assets::<Image>::default();
        let mut map = CurrentMap {
            field: field_texture(&mut images, FLOW_N),
            center: Vec2::splat(f32::INFINITY),
        };
        let rock = RiverBoulder {
            pos: Vec2::ZERO,
            radius: 1.0,
            emerg: 1.0,
        };
        let handle = map.field.clone();
        let texel = |images: &Assets<Image>, x: usize| {
            let start = (160 * FLOW_N + x) * 8;
            images.get(&handle).unwrap().data.as_ref().unwrap()[start..start + 8].to_vec()
        };
        map.refresh(Vec2::ZERO, &[rock], &mut images);
        let before = texel(&images, 165);
        assert_ne!(before, [0; 8]);
        map.refresh(Vec2::X * 8.0, &[rock], &mut images);
        assert_eq!(before, texel(&images, 125));
    }

    #[test]
    fn diving_fish_emits_one_wake_and_shadow_tracks_the_bed() {
        let home = Vec2::new(river_center(-25.0), -25.0);
        let mut fish = [FishAgent {
            pod: 0,
            pos: home,
            y: -0.16,
            vel: Vec2::ZERO,
            yaw: 0.0,
            phase: 0.0,
            cruise_speed: 0.7,
            alarm: 0.0,
            scale: 1.2,
            surface_pulse_cd: 0.0,
        }];
        let mut wakes = Vec::new();
        for i in 0..60 {
            wakes.extend(step_fish_school(
                &mut fish,
                &[home],
                &[],
                home,
                i as f32 * RIPPLE_DT,
                RIPPLE_DT,
            ));
        }
        assert_eq!(wakes.len(), 1);
        let f = fish[0];
        assert!(f.y < -0.48 && f.y > terrain_height(f.pos));
        let sun = Vec3::new(0.68, 0.57, -0.55).normalize();
        let hit = shadow_hit(f, sun);
        assert!((hit.xz() - f.pos).dot(sun.xz()) < 0.0);
        assert!((hit.y - terrain_height(hit.xz()) - 0.035).abs() < 1e-5);
    }

    #[test]
    fn ripple_wake_spreads_damps_and_blocked_by_dry_bank() {
        let mut patch = RipplePatch::default();
        for row in &mut patch.cells {
            for (x, c) in row.iter_mut().enumerate() {
                c.depth = if x < 16 { 0.75 } else { 0.0 };
            }
        }
        patch.origin = Some(IVec2::ZERO);
        patch.remaining = 3.5;

        patch.cells[16][12].velocity = 1.6;
        for _ in 0..35 {
            patch.tick();
        }
        assert!(
            patch.cells[16][14].height.abs() > 1e-4,
            "wave failed to propagate in wet channel"
        );
        assert!(
            patch.cells.iter().all(|row| row[16..]
                .iter()
                .all(|c| c.height == 0.0 && c.velocity == 0.0)),
            "dry bank failed to block shallow-water waves"
        );

        let peak_before: f32 = patch
            .cells
            .iter()
            .flatten()
            .map(|c| c.height.abs())
            .fold(0.0, f32::max);
        for _ in 0..240 {
            patch.tick();
        }
        let peak_after: f32 = patch
            .cells
            .iter()
            .flatten()
            .map(|c| c.height.abs())
            .fold(0.0, f32::max);
        assert!(
            peak_after < peak_before * 0.25,
            "wave did not damp sufficiently: before={peak_before}, after={peak_after}"
        );
    }

    #[test]
    fn ripple_patch_recenter_preserves_waves_and_packs_f16() {
        let mut patch = RipplePatch::default();
        let z = -22.0;
        let river_pt = Vec2::new(river_center(z), z);
        let mut pixels = vec![0u8; RIPPLE_N * RIPPLE_N * 8];
        let info = patch.advance_and_pack(
            river_pt,
            &[],
            &[(river_pt, 1.5, 2.2)],
            RIPPLE_DT * 2.0,
            &mut pixels,
        );
        assert!(
            info.w > 0.0,
            "ripple strength should be active after impulse"
        );
        assert!(
            pixels.iter().any(|&b| b != 0),
            "packed Rgba16Float ripple texture should contain non-zero wave data"
        );

        let sample_before = patch.cells[16][16].height;
        patch.center(river_pt + Vec2::new(RIPPLE_CELL, 0.0), &[]);
        assert_eq!(patch.cells[16][15].height, sample_before);
    }

    #[test]
    fn fish_stay_inside_river_channel_avoid_boulders_and_flee_player() {
        let z = -26.0;
        let rx = river_center(z);
        let rw = river_half_width(z);
        let boulder_pos = Vec2::new(rx - rw * 0.35, z - 1.2);
        let boulder_rad = 1.1;
        let obstacles = vec![(boulder_pos, boulder_rad)];
        let homes = [Vec2::new(rx - rw * 0.35, z)];

        let mut fish: Vec<FishAgent> = (0..6)
            .map(|i| {
                let start = Vec2::new(rx - rw * 0.85, z + i as f32 * 0.35);
                FishAgent {
                    pod: 0,
                    pos: start,
                    y: -0.20,
                    vel: Vec2::new(-0.8, -0.4),
                    yaw: 1.2,
                    phase: i as f32 * 1.1,
                    cruise_speed: 0.7,
                    alarm: 0.0,
                    scale: 1.0,
                    surface_pulse_cd: 0.0,
                }
            })
            .collect();

        // Player wades close to pod -> alarm must spike and fish must dart while staying safe
        let player_xz = Vec2::new(rx - rw * 0.65, z + 0.5);
        let mut saw_alarm = false;
        for step in 0..240 {
            let t = step as f32 * (1.0 / 60.0);
            step_fish_school(&mut fish, &homes, &obstacles, player_xz, t, 1.0 / 60.0);
            for f in &fish {
                if f.alarm > 0.25 {
                    saw_alarm = true;
                }
                let bed = terrain_height(f.pos);
                assert!(
                    bed < -0.15,
                    "fish escaped into dry/ultra-shallow bank: pos={:?}, bed={bed}",
                    f.pos
                );
                let dist_to_rock = f.pos.distance(boulder_pos);
                assert!(
                    dist_to_rock >= boulder_rad + 0.18,
                    "fish penetrated boulder collider: dist={dist_to_rock}, min={}",
                    boulder_rad + 0.18
                );
                assert!(
                    f.y <= -0.15 && f.y <= FISH_MAX_Y + 1e-5,
                    "fish breached above allowed submersion depth: y={}",
                    f.y
                );
                assert!(
                    f.y >= bed + FISH_MIN_BED_CLEARANCE - 1e-4,
                    "fish clipped riverbed: y={}, bed={bed}",
                    f.y
                );
            }
        }
        assert!(
            saw_alarm,
            "fish should become alarmed when player approaches"
        );
    }

    #[test]
    fn player_wading_emits_measurable_ripple_wake_energy() {
        let z = -22.0;
        let start = Vec2::new(river_center(z), z);
        let mut patch = RipplePatch::default();
        let mut pixels = vec![0u8; RIPPLE_N * RIPPLE_N * 8];
        let mut last_pos = None;
        let mut energy = 0.0;
        let mut clock = 0.0;

        // Walk briskly across the river channel for 20 frames
        let vel = Vec2::new(1.8, -1.2);
        let mut pos = start;
        let mut last_info = Vec4::ZERO;
        let mut last_state = Vec4::ZERO;
        for _ in 0..20 {
            let mut impulses = Vec::new();
            let (wading, contact, state) = emit_wading_wake(
                pos,
                vel,
                &mut last_pos,
                &mut energy,
                &mut clock,
                RIPPLE_DT,
                &mut impulses,
            );
            assert!(wading, "traveler in river center must be detected wading");
            assert!(
                !impulses.is_empty(),
                "moving wader must emit bow + V-wake impulses"
            );
            assert!((contact.xy() - pos).length() < 1e-5);
            last_state = state;
            last_info = patch.advance_and_pack(pos, &[], &impulses, RIPPLE_DT, &mut pixels);
            pos += vel * RIPPLE_DT;
        }

        let wake_e = patch.wake_energy();
        assert!(
            wake_e > 0.25,
            "wading must inject substantial shallow-water wave energy, got {wake_e}"
        );
        assert!(last_info.w > 0.5, "ripple info strength should be active");
        assert!(
            last_state.x > 0.5 && last_state.w > 0.4,
            "analytic wading wake state should be active: {last_state:?}"
        );
    }

    #[test]
    fn procedural_river_boulder_mesh_is_watertight_with_outward_normals() {
        use bevy::mesh::VertexAttributeValues;
        let mesh = build_boulder_mesh();
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions");
        };
        let Some(VertexAttributeValues::Float32x3(nor)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("missing normals");
        };
        let Some(Indices::U32(idx)) = mesh.indices() else {
            panic!("missing indices");
        };

        let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
        for tri in idx.chunks_exact(3) {
            for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                let key = if a < b { (a, b) } else { (b, a) };
                *edges.entry(key).or_insert(0) += 1;
            }
        }
        assert!(
            edges.values().all(|&c| c == 2),
            "river boulder mesh must be 100% closed manifold (every edge shared by 2 tris)"
        );
        let centroid = pos.iter().map(|&p| Vec3::from_array(p)).sum::<Vec3>() / pos.len() as f32;
        for (&p, &n) in pos.iter().zip(nor.iter()) {
            let pv = Vec3::from_array(p);
            let nv = Vec3::from_array(n);
            assert!(
                (nv.length() - 1.0).abs() < 1e-3,
                "normal not unit length: {nv:?}"
            );
            assert!(
                nv.dot(pv - centroid) > 0.0,
                "boulder normal points inward at {pv:?}: {nv:?}"
            );
        }
    }
}
