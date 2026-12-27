//! A single billboard batch for fireflies. Local light, shelter and nearby signals
//! determine emergence and courtship. Dormant swarms skip material updates.

use super::wildlife::{breeze_at, canopy_at};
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
    weather::WeatherState, wind::WindField,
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
    /// x = base radius, y = hue tint [0..1], z = pulse phase, w = emergence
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FireflyState {
    Dormant,
    Emerging,
    CourtshipFlashing,
    Sheltering,
}

#[derive(Clone, Copy)]
struct Microclimate {
    light: f32,
    rain: f32,
    wind: Vec2,
    gust: f32,
    shade: f32,
    player: Vec3,
}

#[derive(Clone, Debug)]
struct FireflyAgent {
    home: Vec2,
    roam_radius: f32,
    base_height: f32,
    wander_speed: f32,
    wander_phase: f32,
    bob_freq: f32,
    pulse_freq: f32,
    pulse_phase: f32,
    radius: f32,
    hue: f32,
    is_riverbank: bool,
    pos: Vec3,
    pulse: f32,
    state: FireflyState,
    lift: f32,
    avoidance: Vec2,
}

impl FireflyAgent {
    fn settle(&mut self) {
        self.lift = 0.;
        self.avoidance = Vec2::ZERO;
        self.pulse = 0.;
        self.pos = Vec3::new(
            self.home.x,
            terrain_height(self.home).max(0.) + 0.06,
            self.home.y,
        );
    }

    // Local phase coupling. Each insect sees only nearby active flashes. Distance
    // and a longer reply latency in some individuals leave space between waves.
    fn response(&self, neighbors: &[(Vec3, f32)]) -> f32 {
        let mut sum = 0.;
        let mut weight = 0.;
        for &(p, phase) in neighbors {
            let d2 = p.distance_squared(self.pos);
            if phase < 0. || !(0.001..144.).contains(&d2) {
                continue;
            }
            let w = 1. - d2 / 144.;
            let lag = 0.055 * d2.sqrt() + if self.hue > 0.68 { 0.68 } else { 0. };
            sum += w * (phase - self.pulse_phase - lag).sin();
            weight += w;
        }
        sum / weight.max(1.)
    }

    fn step(&mut self, dt: f32, t: f32, c: Microclimate, neighbors: &[(Vec3, f32)]) {
        use FireflyState::*;
        let damp = if self.is_riverbank { 1. } else { c.shade };
        let light = c.light + 0.035 * (1. - damp) + 0.014 * self.hue;
        let weather_bad = c.rain >= RAIN_HIDE_THRESHOLD
            || c.gust > if self.state == Sheltering { 1.30 } else { 1.55 };
        if light >= SUN_MAX_ELEVATION || weather_bad {
            self.state = if light >= SUN_MAX_ELEVATION {
                Dormant
            } else {
                Sheltering
            };
            if self.lift > 0. {
                self.lift = (self.lift - dt * 0.85).max(0.);
                self.pulse = (self.pulse - dt * 2.).max(0.);
                if self.lift == 0. {
                    self.settle();
                } else {
                    let floor = terrain_height(self.pos.xz()).max(0.) + 0.06;
                    self.pos.y = (self.pos.y - 2. * dt).max(floor);
                }
            }
            return;
        }
        self.lift = (self.lift + dt * (0.32 + 0.16 * damp + 0.08 * self.hue)).min(1.);
        self.state = if self.lift < 1. {
            Emerging
        } else {
            CourtshipFlashing
        };
        let sync = if self.state == CourtshipFlashing {
            self.response(neighbors)
        } else {
            0.
        };
        self.pulse_phase =
            (self.pulse_phase + dt * (self.pulse_freq * TAU + 1.38 * sync)).rem_euclid(TAU);
        let away = self.pos - c.player;
        let push = away.xz().try_normalize().unwrap_or(Vec2::X)
            * (1. - smoothstep(0., 2.6, away.length()))
            * 2.7;
        self.avoidance = (self.avoidance + push * dt) * (-dt * 0.72).exp();
        let w = t * self.wander_speed + self.wander_phase;
        let drift = Vec2::new(
            (w * 0.67).sin() + 0.35 * (w * 1.41).cos(),
            (w * 0.53 + 0.8).cos() + 0.35 * (w * 1.19).sin(),
        ) * self.roam_radius
            + c.wind * ((t * 0.31 + self.wander_phase).sin() * 0.45);
        let rise = smoothstep(0., 1., self.lift);
        let goal = self.home + drift * rise + self.avoidance;
        let xz = self.pos.xz() + (goal - self.pos.xz()).clamp_length_max(dt * 1.45);
        let bob = (t * self.bob_freq + self.wander_phase * 1.9).sin() * 0.32;
        let height = 0.06 + (self.base_height + bob) * rise;
        self.pos = Vec3::new(xz.x, terrain_height(xz).max(0.) + height, xz.y);
        let wave = 0.5 + 0.5 * self.pulse_phase.cos();
        let peak = wave * wave * wave;
        let glow = 0.055 + 0.945 * peak * peak;
        self.pulse = glow
            * rise
            * firefly_visibility(light, c.rain)
            * (1. - 0.35 * smoothstep(1.1, 1.55, c.gust));
    }
}

#[derive(Resource, Debug)]
struct FireflySwarm {
    agents: Vec<FireflyAgent>,
    mat: Handle<FirefliesMat>,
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
fn spawn_initial_fireflies() -> Vec<FireflyAgent> {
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
            pulse_freq: rng.range(0.35, 0.44),
            pulse_phase: rng.range(0.0, TAU),
            radius: rng.range(0.030, 0.048),
            hue: rng.next_f32(),
            is_riverbank,
            pos: Vec3::ZERO,
            pulse: 0.0,
            state: FireflyState::Dormant,
            lift: 0.,
            avoidance: Vec2::ZERO,
        };
        agent.settle();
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
        .add_systems(Update, update_fireflies.after(super::woods::update));
    }
}

fn setup_fireflies(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<FirefliesMat>>,
) {
    let agents = spawn_initial_fireflies();
    let uniforms = FireflyUniforms::default();
    let mat = mats.add(FirefliesMat { uniforms });

    commands.spawn((
        Name::new("Evening Fireflies"),
        Mesh3d(meshes.add(build_firefly_mesh())),
        MeshMaterial3d(mat.clone()),
        NoFrustumCulling,
        NotShadowCaster,
    ));

    commands.insert_resource(FireflySwarm { agents, mat });
}

// The scene blends the key light toward the moon. Its elevation alone would
// silence the swarm at midnight. Use daylight to gate that contribution.
fn ambient_light(tod: super::TimeOfDaySample, overcast: f32) -> f32 {
    tod.light_dir.y * tod.day * (1. - 0.18 * overcast)
}

#[allow(clippy::too_many_arguments)]
fn update_fireflies(
    time: Res<Time>,
    state: Res<SceneState>,
    wind: Res<WindField>,
    weather: Res<WeatherState>,
    cam: Single<&Transform, With<DownsCamera>>,
    images: Res<Assets<Image>>,
    woods: Res<super::woods::Woods>,
    mut swarm: ResMut<FireflySwarm>,
    mut mats: ResMut<Assets<FirefliesMat>>,
) {
    let dt = time.delta_secs().min(0.05);
    let light = ambient_light(state.time_of_day(), weather.overcast);
    let strength = wind.strength * weather.wind_boost();
    if light >= SUN_MAX_ELEVATION
        && swarm
            .agents
            .iter()
            .all(|a| a.state == FireflyState::Dormant && a.lift == 0.)
    {
        return;
    }
    let shade = images.get(&woods.shade);
    // Snapshot before updating so iteration order cannot propagate a whole wave in one frame.
    let signals: [(Vec3, f32); FIREFLY_COUNT] = std::array::from_fn(|i| {
        let a = &swarm.agents[i];
        (
            a.pos,
            if a.state == FireflyState::CourtshipFlashing {
                a.pulse_phase
            } else {
                -1.
            },
        )
    });
    let Some(mat) = mats.get_mut(&swarm.mat) else {
        return;
    };
    let mut peak = 0.0f32;
    let camera = cam.translation.xz();
    for (i, a) in swarm.agents.iter_mut().enumerate() {
        if !state.smoke && a.home.distance_squared(camera) > 95. * 95. {
            let wrapped = camera + (camera - a.home).normalize_or_zero() * 52.;
            let center = river_center(wrapped.y);
            let side = if wrapped.x < center { -1. } else { 1. };
            let bank = river_half_width(wrapped.y);
            if !a.is_riverbank || (center + side * (bank + 2.5) - camera.x).abs() < 72. {
                a.home = if a.is_riverbank || (wrapped.x - center).abs() < bank {
                    Vec2::new(center + side * (bank + 2.5), wrapped.y)
                } else {
                    wrapped
                };
                a.settle();
            }
        }
        let cover = canopy_at(shade, a.home).max_element();
        let breeze = breeze_at(&wind, &images, a.home);
        let climate = Microclimate {
            light,
            rain: weather.rain_intensity,
            wind: breeze.xy(),
            gust: strength * (1. + 0.5 * breeze.z) * (1. - 0.18 * cover),
            shade: cover,
            player: cam.translation,
        };
        a.step(dt, wind.time, climate, &signals);
        peak = peak.max(a.pulse);
        mat.uniforms.pos_pulse[i] = a.pos.extend(a.pulse);
        mat.uniforms.style[i] = Vec4::new(a.radius, a.hue, a.pulse_phase, a.lift);
    }
    mat.uniforms.params = Vec4::new(peak, wind.time, light, weather.rain_intensity);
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

    fn clear(phase: f32) -> Microclimate {
        let sample = super::super::eval_time_of_day(phase);
        Microclimate {
            light: ambient_light(sample, 0.),
            rain: 0.,
            wind: Vec2::X,
            gust: 1.,
            shade: 0.,
            player: Vec3::splat(500.),
        }
    }

    #[test]
    fn fireflies_emerge_from_banks_flash_at_night_and_settle_in_storms() {
        use super::super::{PHASE_MORNING, PHASE_NIGHT, PHASE_SUNSET};
        use FireflyState::*;
        let mut swarm = spawn_initial_fireflies();
        assert_eq!(swarm.len(), FIREFLY_COUNT);
        let a = swarm.iter_mut().find(|a| a.is_riverbank).unwrap();
        a.step(0.05, 0., clear(PHASE_MORNING), &[]);
        assert_eq!(a.state, Dormant);
        assert_eq!(a.pulse, 0.);
        let floor = a.pos.y;
        a.step(0.05, 0.05, clear(PHASE_SUNSET), &[]);
        assert_eq!(a.state, Emerging);
        assert!(a.pos.y > floor && a.lift < 0.1);
        let night = clear(PHASE_NIGHT);
        let mut min = 1.0f32;
        let mut max = 0.0f32;
        for i in 0..180 {
            a.step(0.05, i as f32 * 0.05, night, &[]);
            if i > 80 {
                assert_eq!(a.state, CourtshipFlashing);
                assert!(a.pos.y >= terrain_height(a.pos.xz()).max(0.) + 0.2);
                min = min.min(a.pulse);
                max = max.max(a.pulse);
            }
        }
        assert!(min < 0.1 && max > 0.9);
        let player = a.pos + Vec3::X * 0.5;
        a.step(0.05, 9.1, Microclimate { player, ..night }, &[]);
        assert!(a.avoidance.x < 0.);
        for bad in [
            Microclimate { rain: 0.6, ..night },
            Microclimate { gust: 1.8, ..night },
        ] {
            for _ in 0..30 {
                a.step(0.05, 10., bad, &[]);
            }
            assert_eq!(a.state, Sheltering);
            assert_eq!(a.pulse, 0.);
            assert_eq!(a.lift, 0.);
            a.step(0.05, 10.5, night, &[]);
            assert_eq!(a.state, Emerging);
        }
        for _ in 0..30 {
            a.step(0.05, 11., clear(PHASE_MORNING), &[]);
        }
        assert_eq!(a.state, Dormant);
        assert_eq!(a.pulse, 0.);
    }

    #[test]
    fn fireflies_answer_local_signals_with_a_distance_delay() {
        let mut a = spawn_initial_fireflies().remove(0);
        a.pulse_phase = 0.;
        a.hue = 0.2;
        let neighbor = |d: f32| [(a.pos + Vec3::X * d, 1.3)];
        let close = a.response(&neighbor(2.));
        let far = a.response(&neighbor(9.));
        assert!(close > far && far > 0.);
        assert_eq!(a.response(&neighbor(14.)), 0.);
        assert_eq!(a.response(&[(a.pos + Vec3::X, -1.)]), 0.);
    }

    #[test]
    fn continuous_twilight_and_dawn_drive_the_whole_swarm() {
        let mut swarm = spawn_initial_fireflies();
        let dt = 0.05;
        let steps = (super::super::DAY_CYCLE_SECS / dt) as usize;
        let started = std::time::Instant::now();
        let mut saw_flashes = false;
        for tick in 0..=steps {
            let t = tick as f32 * dt;
            let phase = (t / super::super::DAY_CYCLE_SECS).fract();
            let c = clear(phase);
            let signals: [(Vec3, f32); FIREFLY_COUNT] = std::array::from_fn(|i| {
                let a = &swarm[i];
                (
                    a.pos,
                    if a.state == FireflyState::CourtshipFlashing {
                        a.pulse_phase
                    } else {
                        -1.
                    },
                )
            });
            for a in &mut swarm {
                a.step(dt, t, c, &signals);
                assert!(a.pos.is_finite() && (0.0..=1.0).contains(&a.pulse));
            }
            if (0.66..0.68).contains(&phase) {
                assert!(
                    swarm
                        .iter()
                        .all(|a| a.state == FireflyState::CourtshipFlashing)
                );
                saw_flashes |= swarm.iter().any(|a| a.pulse > 0.9);
            }
        }
        assert!(saw_flashes);
        assert!(
            swarm
                .iter()
                .all(|a| a.state == FireflyState::Dormant && a.pulse == 0.)
        );
        println!(
            "firefly simulation mean {:.3} ms/step",
            started.elapsed().as_secs_f64() * 1000. / (steps + 1) as f64
        );
    }
}
