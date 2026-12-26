//! Evening Fireflies for Rolling Downs:
//! - Single-draw-call GPU-instanced swarm of 64 warm golden-green fireflies drifting slowly
//!   across meadow hollows, woodland margins, and riverbanks above `terrain_height`.
//! - Automatically fades in when sun elevation drops low (`lighting.y < 0.24`, i.e. golden
//!   sunset, dusk, and night), pulses with HDR bioluminescence (`> 1.5` to softly catch `Bloom`),
//!   and tucks away in heavy rain (`rain_intensity > 0.45`) or bright midday sun (vertex-culled
//!   for zero fragment cost at midday).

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
    DownsCamera, SceneState, river_center, river_half_width, smoothstep, terrain_height,
    weather::WeatherState,
    wind::WindField,
};

pub const FIREFLY_COUNT: usize = 64;
pub const SUN_MAX_ELEVATION: f32 = 0.24;
pub const RAIN_HIDE_THRESHOLD: f32 = 0.45;

#[derive(ShaderType, Clone, Debug)]
pub struct FireflyUniforms {
    /// x = visibility [0..1], y = time, z = sun_elevation, w = rain_intensity
    pub params: Vec4,
    /// xyz = world position above terrain, w = effective pulse brightness (<= 0 => culled)
    pub pos_pulse: [Vec4; FIREFLY_COUNT],
    /// x = base radius, y = hue tint [0..1], z = shimmer phase, w = reserved
    pub style: [Vec4; FIREFLY_COUNT],
}

impl Default for FireflyUniforms {
    fn default() -> Self {
        Self {
            params: Vec4::ZERO,
            pos_pulse: [Vec4::ZERO; FIREFLY_COUNT],
            style: [Vec4::new(0.035, 0.5, 0.0, 0.0); FIREFLY_COUNT],
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct FirefliesMat {
    #[uniform(0)]
    pub uniforms: FireflyUniforms,
}

impl Material for FirefliesMat {
    fn vertex_shader() -> ShaderRef {
        "downs_fireflies.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "downs_fireflies.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.5)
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

/// Pure testable helper: fireflies emerge automatically when `sun_elevation < 0.24`
/// (golden sunset, dusk, night) and tuck away in heavy rain (`rain_intensity > 0.45`)
/// or bright midday sun.
pub fn firefly_visibility(sun_elevation: f32, rain_intensity: f32) -> f32 {
    if sun_elevation >= SUN_MAX_ELEVATION || rain_intensity > RAIN_HIDE_THRESHOLD {
        return 0.0;
    }
    let sun_factor = 1.0 - smoothstep(0.11, SUN_MAX_ELEVATION, sun_elevation);
    let rain_factor = 1.0 - smoothstep(0.15, RAIN_HIDE_THRESHOLD, rain_intensity.max(0.0));
    (sun_factor * rain_factor).clamp(0.0, 1.0)
}

#[derive(Clone, Debug)]
pub struct FireflyAgent {
    pub home: Vec2,
    pub roam_radius: f32,
    pub base_height: f32,
    pub wander_speed: f32,
    pub wander_phase: f32,
    pub bob_freq: f32,
    pub pulse_freq: f32,
    pub pulse_phase: f32,
    pub radius: f32,
    pub hue: f32,
    pub is_riverbank: bool,
    pub pos: Vec3,
    pub pulse: f32,
}

impl FireflyAgent {
    pub fn evaluate(&mut self, time: f32, wind_dir: Vec2, visibility: f32) {
        let w = time * self.wander_speed + self.wander_phase;
        let r = self.roam_radius;
        let drift = Vec2::new(
            (w * 0.67).sin() * r + (w * 1.41 + self.wander_phase * 0.7).cos() * (r * 0.35),
            (w * 0.53 + 0.8).cos() * r + (w * 1.19 - self.wander_phase * 0.6).sin() * (r * 0.35),
        ) + wind_dir * ((time * 0.31 + self.wander_phase).sin() * 0.45);

        let xz = self.home + drift;
        let ground = terrain_height(xz).max(0.12);
        let bob = (time * self.bob_freq + self.wander_phase * 1.9).sin() * 0.34
            + (time * self.bob_freq * 0.47 + self.pulse_phase).cos() * 0.16;
        let wy = (ground + self.base_height + bob).max(ground + 0.24);
        self.pos = Vec3::new(xz.x, wy, xz.y);

        // Asymmetric natural bioluminescent pulse (gentle glow-up, warm peak, restful dim phase)
        let wave = (time * self.pulse_freq * TAU + self.pulse_phase).sin() * 0.5 + 0.5;
        let flash = wave.powf(2.2);
        let shimmer = 0.90 + 0.10 * (time * 5.2 + self.pulse_phase * 2.3).sin();
        self.pulse = (0.12 + 0.88 * flash) * shimmer * visibility;
    }
}

#[derive(Resource, Debug)]
pub struct FireflySwarm {
    pub agents: Vec<FireflyAgent>,
    pub mat: Handle<FirefliesMat>,
    pub visibility: f32,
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

/// Deterministic placement of 64 fireflies across overlook meadow hollows, woodland margins,
/// and meandering riverbanks.
pub fn spawn_initial_fireflies() -> Vec<FireflyAgent> {
    let mut rng = Rng(0xF1EF_1927);
    let mut agents = Vec::with_capacity(FIREFLY_COUNT);

    // Overlook sightline basis from (-58, 42) toward (18, -52)
    let look_origin = Vec2::new(-58.0, 42.0);
    let look_fwd = Vec2::new(76.0, -94.0).normalize();
    let look_right = Vec2::new(-look_fwd.y, look_fwd.x);

    for i in 0..FIREFLY_COUNT {
        let (home, is_riverbank, base_h) = if i < 28 {
            // 28 meadow hollow fireflies in foreground & mid-slope grass below the overlook
            let fwd_d = rng.range(5.5, 42.0);
            let spread = 5.5 + fwd_d * 0.42;
            let side_d = rng.range(-spread, spread);
            let mut p = look_origin + look_fwd * fwd_d + look_right * side_d;
            let rc = river_center(p.y);
            let rw = river_half_width(p.y);
            if (p.x - rc).abs() < rw + 2.5 {
                let side = if p.x < rc { -1.0 } else { 1.0 };
                p.x = rc + side * (rw + 4.5 + rng.range(0.0, 9.0));
            }
            (p, false, rng.range(0.65, 2.15))
        } else if i < 52 {
            // 24 riverbank fireflies hovering above damp reeds & grassy banks
            let idx = (i - 28) as f32;
            let z = -80.0 + (idx / 24.0) * 124.0 + rng.range(-4.0, 4.0);
            let rc = river_center(z);
            let rw = river_half_width(z);
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let x = rc + side * (rw + rng.range(0.5, 11.5));
            (Vec2::new(x, z), true, rng.range(0.55, 1.85))
        } else {
            // 12 woodland-margin fireflies drifting near the framing oaks & birches
            let groves = [
                Vec2::new(-57.0, 29.0),
                Vec2::new(-42.0, 41.0),
                Vec2::new(-48.0, 10.0),
                Vec2::new(-34.0, 18.0),
            ];
            let g = groves[(i - 52) % groves.len()];
            let ang = rng.range(0.0, TAU);
            let rad = rng.range(2.5, 9.5);
            let p = g + Vec2::new(ang.cos() * rad, ang.sin() * rad);
            (p, false, rng.range(0.85, 2.65))
        };

        let mut agent = FireflyAgent {
            home,
            roam_radius: if is_riverbank {
                rng.range(2.2, 5.4)
            } else {
                rng.range(2.8, 6.8)
            },
            base_height: base_h,
            wander_speed: rng.range(0.24, 0.48),
            wander_phase: rng.range(0.0, TAU),
            bob_freq: rng.range(0.75, 1.45),
            pulse_freq: rng.range(0.26, 0.52),
            pulse_phase: rng.range(0.0, TAU),
            radius: rng.range(0.030, 0.048),
            hue: rng.next_f32(),
            is_riverbank,
            pos: Vec3::ZERO,
            pulse: 0.0,
        };
        agent.evaluate(0.0, Vec2::X, 0.0);
        agents.push(agent);
    }

    agents
}

/// Single batched mesh of `FIREFLY_COUNT` camera-facing billboard quads (1 draw call).
fn build_firefly_mesh() -> Mesh {
    let mut pos = Vec::with_capacity(FIREFLY_COUNT * 4);
    let mut norm = Vec::with_capacity(FIREFLY_COUNT * 4);
    let mut uv = Vec::with_capacity(FIREFLY_COUNT * 4);
    let mut col = Vec::with_capacity(FIREFLY_COUNT * 4);
    let mut idx = Vec::with_capacity(FIREFLY_COUNT * 6);

    for i in 0..FIREFLY_COUNT {
        let base = (i * 4) as u32;
        let id = i as f32;
        for &(u, v) in &[(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pos.push([0.0, 0.0, 0.0]);
            norm.push([0.0, 1.0, 0.0]);
            uv.push([u, v]);
            col.push([id, 0.0, 0.0, 1.0]);
        }
        idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, norm)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
    .with_inserted_indices(Indices::U32(idx))
}

pub struct FirefliesPlugin;

impl Plugin for FirefliesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<FirefliesMat> {
            prepass_enabled: false,
            shadows_enabled: false,
            ..default()
        })
        .add_systems(Startup, setup_fireflies.after(super::setup))
        .add_systems(Update, update_fireflies.after(super::sync_materials));
    }
}

fn setup_fireflies(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<FirefliesMat>>,
) {
    let agents = spawn_initial_fireflies();
    let mut uniforms = FireflyUniforms::default();
    for (i, a) in agents.iter().enumerate() {
        uniforms.style[i] = Vec4::new(a.radius, a.hue, a.pulse_phase, 0.0);
    }
    let mat = mats.add(FirefliesMat { uniforms });

    commands.spawn((
        Name::new("Evening Fireflies"),
        Mesh3d(meshes.add(build_firefly_mesh())),
        MeshMaterial3d(mat.clone()),
        NoFrustumCulling,
        NotShadowCaster,
    ));

    commands.insert_resource(FireflySwarm {
        agents,
        mat,
        visibility: 0.0,
    });
}

fn update_fireflies(
    time: Res<Time>,
    state: Res<SceneState>,
    wind: Res<WindField>,
    weather: Res<WeatherState>,
    cam: Single<&Transform, With<DownsCamera>>,
    mut swarm: ResMut<FireflySwarm>,
    mut mats: ResMut<Assets<FirefliesMat>>,
) {
    let dt = time.delta_secs().min(0.05);
    let sun_dir = if state.golden_hour {
        Vec3::new(0.64, 0.165, -0.75).normalize()
    } else {
        Vec3::new(0.68, 0.57, -0.55).normalize()
    };
    let target_vis = firefly_visibility(sun_dir.y, weather.rain_intensity);

    // On smoke captures snap immediately so frame 5 reflects steady sunset visibility;
    // in interactive play blend smoothly on [T] or rain changes.
    if state.smoke {
        swarm.visibility = target_vis;
    } else {
        let rate = (dt * 2.4).min(1.0);
        swarm.visibility += (target_vis - swarm.visibility) * rate;
        if swarm.visibility < 0.002 && target_vis == 0.0 {
            swarm.visibility = 0.0;
        }
    }

    let vis = swarm.visibility;
    let Some(mat) = mats.get_mut(&swarm.mat) else {
        return;
    };
    mat.uniforms.params = Vec4::new(vis, wind.time, sun_dir.y, weather.rain_intensity);

    // Zero CPU agent work & zero GPU fragment cost at midday / heavy rain!
    if vis <= 0.001 {
        return;
    }

    let cam_xz = cam.translation.xz();
    let t = wind.time;
    let wind_dir = wind.main_dir;

    for (i, agent) in swarm.agents.iter_mut().enumerate() {
        // Gently re-home far-behind fireflies during long walks so the meadow stays alive around the player.
        if !state.smoke && agent.home.distance_squared(cam_xz) > 95.0 * 95.0 {
            let offset = agent.home - cam_xz;
            let wrapped = cam_xz - offset.normalize_or_zero() * 52.0;
            if agent.is_riverbank {
                let rc = river_center(wrapped.y);
                let rw = river_half_width(wrapped.y);
                let side = if wrapped.x < rc { -1.0 } else { 1.0 };
                agent.home = Vec2::new(rc + side * (rw + 4.5), wrapped.y);
            } else {
                agent.home = wrapped;
            }
        }

        agent.evaluate(t, wind_dir, vis);
        mat.uniforms.pos_pulse[i] = Vec4::new(agent.pos.x, agent.pos.y, agent.pos.z, agent.pulse);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firefly_visibility_gates_on_sun_elevation_and_rain() {
        // Midday sun (lighting.y ~ 0.546) -> strictly 0 (zero fragment cost)
        assert_eq!(firefly_visibility(0.546, 0.0), 0.0);
        assert_eq!(firefly_visibility(SUN_MAX_ELEVATION, 0.0), 0.0);

        // Golden hour sunset (lighting.y ~ 0.165) -> clearly visible
        let sunset_vis = firefly_visibility(0.165, 0.0);
        assert!(
            sunset_vis > 0.45 && sunset_vis < 0.95,
            "expected warm golden-hour presence, got {sunset_vis}"
        );

        // Dusk / night -> full peak visibility
        let dusk_vis = firefly_visibility(0.06, 0.0);
        let night_vis = firefly_visibility(-0.12, 0.0);
        assert!((dusk_vis - 1.0).abs() < 1e-5, "dusk_vis={dusk_vis}");
        assert!((night_vis - 1.0).abs() < 1e-5, "night_vis={night_vis}");
        assert!(dusk_vis > sunset_vis);

        // Heavy rain (> 0.45) tucks fireflies away even at night
        assert_eq!(firefly_visibility(0.05, 0.46), 0.0);
        assert_eq!(firefly_visibility(-0.10, 0.95), 0.0);

        // Light drizzle partially dims fireflies without hiding them completely
        let drizzle = firefly_visibility(0.05, 0.25);
        assert!(drizzle > 0.2 && drizzle < dusk_vis, "drizzle={drizzle}");
    }

    #[test]
    fn fireflies_stay_above_terrain_and_pulse_organically() {
        let mut agents = spawn_initial_fireflies();
        assert_eq!(agents.len(), FIREFLY_COUNT);

        let mut min_pulse = f32::INFINITY;
        let mut max_pulse = 0.0f32;
        for step in 0..20 {
            let t = step as f32 * 0.4;
            for a in &mut agents {
                a.evaluate(t, Vec2::new(0.8, 0.6), 0.8);
                let ground = terrain_height(a.pos.xz()).max(0.12);
                assert!(
                    a.pos.y >= ground + 0.20,
                    "firefly clipped below terrain: y={} ground={}",
                    a.pos.y,
                    ground
                );
                min_pulse = min_pulse.min(a.pulse);
                max_pulse = max_pulse.max(a.pulse);
            }
        }
        assert!(max_pulse > 0.70, "expected bright pulse peak, got {max_pulse}");
        assert!(min_pulse < 0.25, "expected dim pulse trough, got {min_pulse}");
    }
}
