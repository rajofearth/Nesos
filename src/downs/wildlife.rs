//! Persistent wildlife schedules, local habitat selection and steering.
//! CPU agents share three meshes. The GPU poses the wings from their flight effort.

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
    DownsCamera, SceneState, hash21, river_center, river_half_width, smoothstep, snoise,
    terrain_height, weather::WeatherState, wind::WindField,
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

// The wind simulation keeps the same RGBA16F texture on the CPU for grass.
// Sample it in place. Outside the simulated square only the prevailing wind is known.
pub(super) fn breeze_at(wind: &WindField, images: &Assets<Image>, p: Vec2) -> Vec3 {
    let uv = (p - wind.center) / super::wind::WIND_SPAN + 0.5;
    let cell = (uv * super::wind::WIND_GRID as f32).floor().as_ivec2();
    if cell.min_element() >= 0
        && let Some(image) = images.get(&wind.texture)
        && let Ok(sample) = image.get_color_at(cell.x as u32, cell.y as u32)
    {
        let c = sample.to_linear();
        return Vec3::new(c.red, c.green, c.blue);
    }
    (wind.main_dir * 0.45).extend(0.0)
}

pub(super) fn canopy_at(shade: Option<&Image>, p: Vec2) -> Vec2 {
    // Projected shade and overhead canopy cover from woods::canopy_map.
    let xy = p.floor().as_ivec2().rem_euclid(IVec2::splat(1024));
    let i = ((xy.y * 1024 + xy.x) * 4) as usize;
    shade
        .and_then(|img| img.data.as_deref())
        .and_then(|bytes| bytes.get(i..i + 3))
        .map_or(Vec2::ZERO, |c| Vec2::new(c[0] as f32, c[2] as f32) / 255.)
}

fn at(xz: Vec2, y: f32) -> Vec3 {
    Vec3::new(xz.x, y, xz.y)
}

#[derive(Clone, Copy)]
struct Conditions {
    phase: f32,
    daylight: f32,
    rain: f32,
    cloud: f32,
    wind: Vec2,
    player: Vec3,
    sprint: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BirdState {
    Roosting,
    DawnForaging,
    ThermalSoaring,
    RiverSkimming,
    StartledFlee,
    DuskReturn,
}

#[derive(Debug)]
struct BirdAgent {
    state: BirdState,
    center: Vec2,
    radius: f32,
    circulation: f32,
    altitude: f32,
    roost: Vec3,
    target: Vec3,
    pos: Vec3,
    vel: Vec3,
    fwd: Vec3,
    scale: f32,
    tint: f32,
    seed: f32,
    energy: f32,
    thirst: f32,
    timer: f32,
    cooldown: f32,
    bank: f32,
    flap_phase: f32,
    effort: f32,
    fold: f32,
}

impl BirdAgent {
    fn returning(&self, c: Conditions) -> bool {
        // Stagger takeoff and landings. Resume after a shower only once it eases.
        let rain_limit = if matches!(self.state, BirdState::Roosting | BirdState::DuskReturn) {
            0.37
        } else {
            0.55
        };
        c.rain > rain_limit
            || (0.301 + self.tint * 0.079..0.835 + self.tint * 0.025).contains(&c.phase)
    }

    fn choose_roost(&mut self, trees: impl Iterator<Item = (Vec3, f32, f32)>, c: Conditions) {
        let near = self.center + Vec2::from_angle(self.seed) * self.radius;
        if let Some((base, size, breadth)) = trees.filter(|(_, s, _)| *s > 1.15).min_by(|a, b| {
            a.0.xz()
                .distance_squared(near)
                .total_cmp(&b.0.xz().distance_squared(near))
        }) {
            let offset = Vec2::from_angle(self.seed) * (size * breadth * 0.65);
            self.roost = base + at(offset, size * (2.6 + self.tint * 0.65));
        }
        // A world loaded at night starts settled. Later clock/weather changes always fly home.
        if self.returning(c) && (c.daylight < 0.45 || c.rain > 0.55) {
            self.state = BirdState::Roosting;
            self.pos = self.roost;
            self.vel = Vec3::ZERO;
            self.effort = 0.;
            self.fold = 1.;
        }
    }

    fn step(&mut self, dt: f32, time: f32, c: Conditions, flock: &[Vec3]) {
        use BirdState::*;
        self.timer -= dt;
        self.cooldown -= dt;
        let away = self.pos.xz() - c.player.xz();
        let low = self.pos.y < c.player.y + 5. && self.pos.y > c.player.y - 4.;
        if c.sprint
            && self.cooldown <= 0.
            && away.length_squared() < 8.5 * 8.5
            && (self.state == Roosting || low)
        {
            self.state = StartledFlee;
            self.timer = 1.7 + self.tint;
            self.cooldown = 8.;
            let escape =
                (away.normalize_or_zero() + Vec2::from_angle(self.seed) * 0.75).normalize_or_zero();
            self.target = self.pos + at(escape * 35., 22.);
        }

        let prev = self.state;
        // Finish the initial escape before returning even on a dark night.
        if self.state == StartledFlee && self.timer > 0. {
            self.thirst = self.thirst.min(0.9);
        } else if self.returning(c) {
            if self.pos.distance_squared(self.roost) < 0.025 {
                self.state = Roosting;
                self.pos = self.roost;
                self.vel = Vec3::ZERO;
                self.bank = 0.;
                self.effort = 0.;
                self.fold = (self.fold + dt * 3.).min(1.);
                self.energy = (self.energy + dt * 0.15).min(1.);
                return;
            }
            self.state = DuskReturn;
        } else if self.state == RiverSkimming && self.timer > 0. {
            if self.pos.y < 0.78 && (self.pos.x - river_center(self.pos.z)).abs() < 6. {
                self.thirst = 0.;
                self.timer = self.timer.min(1.35);
                let z = self.pos.z + self.circulation * 9.;
                self.target = Vec3::new(river_center(z), 0.42, z);
            }
        } else if self.thirst >= 1. && self.state != RiverSkimming && self.cooldown <= 0. {
            self.state = RiverSkimming;
            let z = self.pos.z + self.circulation * 16.;
            self.target = Vec3::new(river_center(z), 0.42, z);
            self.timer = 5. + self.pos.distance(self.target) / 6.;
        } else if c.phase >= 0.81 || c.phase < 0.07 * (self.tint - 0.44) || c.cloud > 0.76 {
            self.state = DawnForaging;
        } else {
            self.state = ThermalSoaring;
        }

        if prev == RiverSkimming && self.state != prev {
            self.thirst = 0.;
        }
        if self.state != RiverSkimming {
            self.thirst += dt * (0.008 + 0.008 * self.tint) * c.daylight;
        }
        let mut desired = match self.state {
            Roosting => unreachable!(),
            DuskReturn => ((self.roost - self.pos) * 1.45).clamp_length_max(12.),
            StartledFlee => (self.target - self.pos).normalize_or_zero() * 15.,
            RiverSkimming => ((self.target - self.pos) * 1.7).clamp_length_max(13.),
            DawnForaging => {
                if prev != DawnForaging
                    || self.pos.xz().distance_squared(self.target.xz()) < 6. * 6.
                    || self.timer <= 0.
                {
                    let z = self.center.y + (time * 0.31 + self.seed).sin() * 34.;
                    let side = if self.center.x < river_center(z) {
                        -1.
                    } else {
                        1.
                    };
                    let x = river_center(z) + side * (river_half_width(z) + 8. + self.tint * 26.);
                    self.target = Vec3::new(x, 0., z);
                    self.timer = 4. + self.tint * 3.;
                }
                let v = (self.target.xz() - self.pos.xz()).normalize_or_zero() * 9.;
                let h = terrain_height(self.pos.xz() + v * 0.45).max(0.)
                    + 3.6
                    + 1.7 * (time * 1.35 + self.seed).sin();
                at(v, (h - self.pos.y).clamp(-6., 5.))
            }
            ThermalSoaring => {
                // Tangent plus radial correction around the same drifting updraft.
                // Members rejoin from wherever a drink or fright left them.
                let core = self.center + c.wind * (time * 0.14).sin() * 6.;
                let radial = self.pos.xz() - core;
                let n = radial.try_normalize().unwrap_or(Vec2::X);
                let tangent = n.perp() * self.circulation;
                let v = tangent * 9. + n * ((self.radius - radial.length()) * 0.65).clamp(-10., 8.);
                let lift = 1. - 0.6 * c.cloud;
                let high = (self.altitude * lift + (time * 0.52 + self.seed).sin() * 4.)
                    .clamp(BIRD_MIN_ALT, BIRD_MAX_ALT);
                at(v, ((high - self.pos.y) * 0.95).clamp(-5., 4.5))
            }
        };
        if matches!(self.state, DawnForaging | ThermalSoaring) {
            for &other in flock {
                let separation = self.pos - other;
                let d2 = separation.length_squared();
                if d2 < 16. {
                    desired += separation * ((16. - d2) / (d2 + 1.));
                }
            }
        }

        let old = self.vel;
        let response = match self.state {
            StartledFlee => 6.,
            DuskReturn | RiverSkimming => 4.5,
            _ => 2.4,
        };
        self.vel = old.lerp(desired, 1. - (-response * dt).exp());
        self.pos += self.vel * dt;
        let floor = terrain_height(self.pos.xz()).max(0.)
            + if self.state == RiverSkimming {
                0.36
            } else {
                1.05
            };
        self.pos.y = self.pos.y.max(floor);
        if self.pos.y <= floor {
            self.vel.y = self.vel.y.max(0.);
        }
        let accel = (self.vel - old) / dt.max(0.001);
        if self.vel.length_squared() > 0.05 {
            self.fwd = self.vel.normalize();
        }

        // Signed lateral acceleration = v^2 / turn radius. Integrate wing phase
        // here so changes in effort never jump the shader to a different stroke.
        let lateral = self.fwd.xz().normalize_or_zero().perp_dot(accel.xz());
        let bank = (lateral / 9.81).atan().clamp(-0.88, 0.88);
        self.bank += (bank - self.bank) * (dt * 5.).min(1.);
        let demand = (self.vel.y * 0.38 + accel.y * 0.085).clamp(0., 1.);
        let drive = match self.state {
            StartledFlee => 1.,
            DawnForaging if self.vel.y > -0.3 => 0.43 + demand * 0.57,
            _ => demand * (1. - self.bank.abs() * 0.55),
        };
        self.energy = (self.energy + dt * (0.16 - self.effort * 0.42)).clamp(0., 1.);
        let effort = if self.state == StartledFlee {
            1.
        } else {
            drive * (0.54 + 0.46 * self.energy)
        };
        self.effort += (effort - self.effort) * (dt * 9.).min(1.);
        self.fold = (self.fold - dt * 7.).max(0.);
        let hz =
            2.6 + self.tint + self.effort * 2.4 + if self.state == StartledFlee { 1.8 } else { 0. };
        self.flap_phase = (self.flap_phase + hz * TAU * dt).rem_euclid(TAU);
    }
}

fn spawn_initial_birds() -> Vec<BirdAgent> {
    let mut rng = Rng(0xB18D_42F1);
    let mut birds = Vec::with_capacity(BIRD_COUNT);
    for (center, height, circulation) in [
        (Vec2::new(4., -32.), 28., 1.),
        (Vec2::new(36., -92.), 38., -1.),
        (Vec2::new(-28., -76.), 45., 1.),
    ] {
        let base = rng.range(0., TAU);
        for i in 0..BIRD_COUNT / 3 {
            let seed = base + i as f32 * 0.48 + rng.range(-0.18, 0.18);
            let radius = rng.range(24., 44.);
            let altitude = height + rng.range(-4., 4.);
            let n = Vec2::from_angle(seed);
            let xz = center + n * radius;
            let fwd = at(n.perp() * circulation, 0.);
            let roost = at(xz, terrain_height(xz).max(0.) + 1.2);
            birds.push(BirdAgent {
                state: BirdState::ThermalSoaring,
                center,
                radius,
                circulation,
                altitude,
                roost,
                target: roost,
                pos: at(xz, altitude),
                vel: fwd * 9.,
                fwd,
                seed,
                scale: rng.range(1.25, 1.78),
                tint: rng.next_f32(),
                energy: rng.range(0.6, 1.),
                thirst: rng.range(0., 0.96),
                timer: 0.,
                cooldown: 0.,
                bank: 0.,
                flap_phase: rng.range(0., TAU),
                effort: 0.,
                fold: 0.,
            });
        }
    }
    birds
}

// Mode 4 uses two independent filters. grass::prepare_visible_cells uses
// quintic noise. vs_flora then uses cubic noise and the baked clump texture.
fn vnoise(p: Vec2) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (3. - 2. * f);
    let row = |q| hash21(q).lerp(hash21(q + Vec2::X), u.x);
    row(i).lerp(row(i + Vec2::Y), u.y)
}

fn clump_pull(image: &Image, p: Vec2) -> Vec2 {
    let size = super::field::CLUMP_GRID as i32;
    let uv = p / 10.5 * size as f32 - 0.5;
    let cell = uv.floor().as_ivec2();
    let f = uv - uv.floor();
    let sample = |d: IVec2| {
        let q = (cell + d).rem_euclid(IVec2::splat(size));
        let c = image
            .get_color_at(q.x as u32, q.y as u32)
            .unwrap()
            .to_linear();
        Vec3::new(c.green, c.blue, c.alpha)
    };
    let a = sample(IVec2::ZERO).lerp(sample(IVec2::X), f.x);
    let b = sample(IVec2::Y).lerp(sample(IVec2::ONE), f.x);
    let clump = a.lerp(b, f.y);
    (clump.xy() * 2. - 1.) * (0.68 * 0.72 * clump.z)
}

#[derive(Clone, Copy, Debug)]
struct Flower {
    root: Vec2,
    ground: f32,
    height: f32,
    yaw: f32,
    petal_offset: Vec2,
}

impl Flower {
    fn from_cell(cell: Vec2, clump: Option<&Image>) -> Option<Self> {
        let key = Vec2::new(4. * 47.3, 4. * 19.1);
        let rx = hash21(cell + key);
        let jitter = Vec2::new(rx, hash21(cell + (key + Vec2::new(37.2, 17.9))));
        let p = (cell + (0.06 + jitter * 0.88)) * 0.68;
        let patch = 0.5 + 0.5 * snoise(p * 0.14 + Vec2::new(4. * 5.1, -4. * 3.7));
        let sub = 0.5 + 0.5 * snoise(p * 0.36 + Vec2::new(-7.3, 11.2));
        let cluster = 0.68 * patch + 0.32 * sub;
        if cluster < 0.48
            || hash21(cell + Vec2::new(91.7 + 4. * 13., 23.4))
                > 0.30 + 0.64 * smoothstep(0.48, 0.76, cluster)
        {
            return None;
        }
        let ry = hash21(cell + key + Vec2::new(37.2, 17.9));
        let p = (cell + 0.06 + Vec2::new(rx, ry) * 0.88) * 0.68;
        let warp = Vec2::new(
            vnoise(p * 0.08 + Vec2::new(3.1, 7.9)),
            vnoise(p * 0.08 + Vec2::new(-6.4, 2.2)),
        ) - 0.5;
        let cp = p + warp * 4.5;
        let density = 0.58 * vnoise(cp * 0.13 + Vec2::new(12.7, -5.3))
            + 0.42 * vnoise(cp * 0.42 + Vec2::new(-9.1, 14.6));
        if density < 0.52
            || hash21(cell + Vec2::new(4. * 83.7 + 13.1, 4. * 29.3 + 5.7))
                > smoothstep(0.50, 0.78, density)
        {
            return None;
        }
        let root = p + clump.map_or(Vec2::ZERO, |img| clump_pull(img, p));
        let ground = terrain_height(root);
        if ground < 0.16 || super::puddle_depth(root, ground) > 0.008 {
            return None;
        }
        let species = smoothstep(0.22, 0.78, vnoise(root * 0.14 + Vec2::new(11.4, -7.8)));
        let base = if species >= 0.86 {
            0.53
        } else if (0.30..0.56).contains(&species) {
            0.37
        } else {
            0.42
        };
        let height = (base + 0.24 * ry)
            * (0.68 + 0.5 * smoothstep(0.50, 0.82, density))
            * (1. - 0.24 * smoothstep(5.5, 21., ground))
            * 1.04;
        let petal_offset =
            Vec2::from_angle(rx * TAU + 0.35) * if species >= 0.86 { 0.1764 } else { 0.14 };
        Some(Self {
            root,
            ground,
            height,
            yaw: rx,
            petal_offset,
        })
    }

    // Follow the primary flower head, including the same bending as vs_flora.
    fn head(self, time: f32, wind: Vec3, cover: f32) -> Vec3 {
        let h = self.height * (1. - 0.65 * cover);
        let w = wind.xy();
        let dir = w.try_normalize().unwrap_or(Vec2::new(0.78, -0.62));
        let along = self.root.dot(dir);
        let across = self.root.dot(dir.perp());
        let a = (along * 0.42 - time * 2.35 + (across * 0.28 + time * 0.75).sin() * 1.4).sin()
            * 0.5
            + 0.5;
        let b = (along * 0.95 - time * 3.8 - across * 0.55).sin() * 0.5 + 0.5;
        let eddy = (across * 0.68 + along * 0.31 - time * 1.95).sin()
            * (along * 0.52 - across * 0.44 + time * 1.35).cos();
        let gust = w * ((0.38 + 0.92 * a * a + 0.45 * b) * (0.82 + 0.55 * wind.z))
            + dir.perp() * eddy * (0.24 + 0.38 * w.length() + 0.25 * wind.z);
        let bob = Vec2::new(
            (time * 4.8 + self.root.dot(Vec2::new(1.8, 1.3)) + self.yaw * TAU).sin(),
            (time * 4.2 + self.root.dot(Vec2::new(1.1, 2.1))).cos(),
        ) * (0.020 + 0.032 * wind.z);
        let sway = gust * h * (0.32 + 0.32 * self.yaw) + bob;
        at(
            self.root + self.petal_offset * h + sway,
            self.ground + 1.05 * h - sway.length().min(h * 0.6) * 0.26,
        )
    }
}

#[derive(Debug)]
struct Insect {
    pos: Vec3,
    vel: Vec3,
    fwd: Vec3,
    phase: f32,
    scale: f32,
    tint: f32,
    amplitude: f32,
    rest: f32,
    visibility: f32,
}

impl Insect {
    fn new(rng: &mut Rng, home: Vec2, size: f32) -> Self {
        Self {
            pos: at(home, terrain_height(home).max(0.) + rng.range(1., 1.95)),
            vel: Vec3::ZERO,
            fwd: at(Vec2::from_angle(rng.range(0., TAU)), 0.),
            phase: rng.range(0., TAU),
            scale: rng.range(size, size + 0.06),
            tint: rng.next_f32(),
            amplitude: 1.,
            rest: 0.,
            visibility: 1.,
        }
    }
    fn fly(&mut self, dt: f32, desired: Vec3, response: f32) {
        self.vel = self.vel.lerp(desired, 1. - (-response * dt).exp());
        self.pos += self.vel * dt;
        self.pos.y = self
            .pos
            .y
            .max(terrain_height(self.pos.xz()).max(0.) + 0.065);
        if self.vel.length_squared() > 0.025 {
            let dir = self.vel * Vec3::new(1., 0.22, 1.);
            self.fwd = self
                .fwd
                .lerp(dir.normalize(), (dt * 10.).min(1.))
                .try_normalize()
                .unwrap_or(Vec3::Z);
        }
    }
    fn wings(&mut self, dt: f32, hz: f32, amp: f32, rest: f32) {
        self.phase = (self.phase + dt * TAU * hz).rem_euclid(TAU);
        self.amplitude += (amp - self.amplitude) * (dt * 10.).min(1.);
        self.rest += (rest - self.rest) * (dt * 7.).min(1.);
        self.visibility = (self.visibility + dt * 2.).min(1.);
    }
    fn shelter(&mut self, dt: f32, dark: bool) {
        if self.visibility == 0. {
            return;
        }
        self.pos.y = (self.pos.y - 2.6 * dt).max(terrain_height(self.pos.xz()).max(0.) + 0.065);
        self.vel = Vec3::ZERO;
        self.rest = (self.rest + dt * 3.).min(1.);
        self.visibility = if dark {
            0.
        } else {
            (self.visibility - dt * 1.25).max(0.)
        };
        if self.visibility == 0. {
            self.pos.y = terrain_height(self.pos.xz()).max(0.) + 0.065;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ButterflyState {
    ForagingFlight,
    NectarFeeding,
    StartledDart,
    Sheltering,
}

#[derive(Debug)]
struct Butterfly {
    body: Insect,
    flowers: Vec<Flower>,
    flower: usize,
    state: ButterflyState,
    timer: f32,
    cooldown: f32,
    escape: Vec2,
}

impl Butterfly {
    fn visit_next(&mut self, shade: Option<&Image>, player: Vec3) {
        let n = self.flowers.len();
        let mut best = f32::NEG_INFINITY;
        let first = self.flower;
        for k in 1..n {
            let id = (first + k) % n;
            let p = self.flowers[id].root;
            let light = 1. - canopy_at(shade, p).max_element();
            let distance = p.distance(self.body.pos.xz());
            let score = light * 3.
                - (distance - 3.2).abs() * 0.18
                - (3.5 - p.distance(player.xz())).max(0.)
                - 0.08 * k as f32;
            if score > best {
                best = score;
                self.flower = id;
            }
        }
    }

    fn step(
        &mut self,
        dt: f32,
        time: f32,
        c: Conditions,
        gust: f32,
        shade: Option<&Image>,
        wind: Vec3,
    ) {
        use ButterflyState::*;
        let limit = if self.state == Sheltering { 1.29 } else { 1.53 };
        if c.daylight < 0.62 || c.rain > RAIN_HIDE_THRESHOLD || c.cloud > 0.79 || gust > limit {
            self.state = Sheltering;
            self.body.shelter(dt, c.daylight < 0.25);
            return;
        }
        self.timer -= dt;
        self.cooldown -= dt;
        let away = self.body.pos - c.player;
        if away.length_squared() < 3.5 * 3.5 && self.cooldown <= 0. {
            self.escape = away.xz().try_normalize().unwrap_or(Vec2::X);
            self.timer = 0.88;
            self.cooldown = 2.2;
            self.state = StartledDart;
        }
        if self.state == Sheltering
            || (matches!(self.state, NectarFeeding | StartledDart) && self.timer <= 0.)
        {
            self.visit_next(shade, c.player);
            self.state = ForagingFlight;
            return;
        }
        let flower = self.flowers[self.flower];
        let head = flower.head(time, wind, canopy_at(shade, flower.root).y);
        let b = &mut self.body;
        match self.state {
            StartledDart => {
                let zig = (self.timer * 19.).sin();
                b.fly(
                    dt,
                    at(
                        self.escape * 4.4 + self.escape.perp() * zig * 3.8,
                        1.5 * zig + 0.95,
                    ),
                    16.,
                );
                b.wings(dt, 12.5, 1.1, 0.);
            }
            ForagingFlight => {
                let delta = head - b.pos;
                let approach = smoothstep(0.15, 1.9, delta.xz().length());
                let w = time * 3.7 + b.tint * TAU;
                let path = at(
                    delta.xz().normalize_or_zero().perp() * w.sin() * 0.55,
                    0.95 + 0.24 * (w * 1.37).cos(),
                );
                b.fly(
                    dt,
                    ((delta + path * approach) * 3.4).clamp_length_max(1.85),
                    6.,
                );
                b.wings(dt, 7.2 + b.tint, 0.87, 0.);
                if delta.length_squared() < 0.11 * 0.11 {
                    self.state = NectarFeeding;
                    self.timer = 1.8 + 3.4 * b.tint;
                }
            }
            NectarFeeding => {
                b.pos = b.pos.lerp(head, (dt * 18.).min(1.));
                b.vel = Vec3::ZERO;
                b.wings(dt, 0.35 + b.tint * 0.2, 0., 1.);
            }
            Sheltering => unreachable!(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragonflyState {
    Patrolling,
    Hovering,
    Intercepting,
    Perching,
    Sheltering,
}

#[derive(Debug)]
struct Dragonfly {
    body: Insect,
    state: DragonflyState,
    home: Vec2,
    side: f32,
    beat: f32,
    timer: f32,
    target: Vec3,
    perch_next: bool,
}

impl Dragonfly {
    fn step(
        &mut self,
        dt: f32,
        c: Conditions,
        gust: f32,
        reed: Option<Vec3>,
        rivals: &[(Vec3, Vec3)],
    ) {
        use DragonflyState::*;
        let b = &mut self.body;
        if c.daylight < 0.5
            || c.rain > 0.19
            || c.cloud > 0.86
            || gust > if self.state == Sheltering { 1.37 } else { 1.62 }
        {
            self.state = Sheltering;
            b.shelter(dt, c.daylight < 0.25);
            return;
        }
        self.timer -= dt;
        if self.state == Sheltering
            || (self.state == Perching
                && (self.timer <= 0. || b.pos.distance_squared(c.player) < 7.))
        {
            self.state = Patrolling;
            self.timer = 3. + b.tint * 3.;
        }
        match self.state {
            Patrolling => {
                self.beat += dt * (0.76 + b.tint * 0.36);
                let z = self.home.y + self.beat.sin() * 5.;
                let x = river_center(z)
                    + self.side * (river_half_width(z) * 0.77 + (self.beat * 2.).sin() * 2.2);
                let p = Vec2::new(x, z);
                let patrol = at(p, terrain_height(p).max(0.) + 0.68 + b.tint * 0.52);
                b.fly(dt, ((patrol - b.pos) * 5.).clamp_length_max(5.8), 10.);
                if self.timer <= 0. {
                    self.target = b.pos;
                    self.state = Hovering;
                    self.timer = 0.7 + 1.2 * b.tint;
                }
            }
            Hovering => {
                b.vel = Vec3::ZERO;
                b.pos = self.target;
                // Lead a nearby trespasser, or strike a virtual midge above this beat.
                let rival = rivals
                    .iter()
                    .filter(|(p, _)| {
                        let d = p.distance_squared(b.pos);
                        (0.04..25.).contains(&d)
                    })
                    .min_by(|a, d| {
                        a.0.distance_squared(b.pos)
                            .total_cmp(&d.0.distance_squared(b.pos))
                    });
                if self.timer <= 0. || rival.is_some() {
                    self.target = if let Some((p, v)) = rival {
                        *p + *v * (p.distance(b.pos) / 10.)
                    } else {
                        b.pos + at(Vec2::from_angle(self.beat) * 2.8, 0.6)
                    };
                    self.timer = 0.62;
                    self.state = Intercepting;
                }
            }
            Intercepting => {
                b.fly(dt, ((self.target - b.pos) * 12.).clamp_length_max(10.), 18.);
                if self.timer <= 0. || b.pos.distance_squared(self.target) < 0.06 {
                    if self.perch_next
                        && let Some(tip) = reed
                    {
                        self.target = tip;
                        self.state = Perching;
                        self.timer = 1.9 + b.pos.distance(tip) / 4.;
                    } else {
                        self.state = Patrolling;
                        self.timer = 3.5 + 2. * b.tint;
                    }
                    self.perch_next = !self.perch_next;
                }
            }
            Perching => {
                if let Some(tip) = reed {
                    self.target = tip;
                }
                let delta = self.target - b.pos;
                if delta.length_squared() < 0.06 * 0.06 {
                    b.pos = self.target;
                    b.vel = Vec3::ZERO;
                    b.wings(dt, 0., 0., 1.);
                    return;
                }
                b.fly(dt, (delta * 6.).clamp_length_max(5.), 12.);
            }
            Sheltering => unreachable!(),
        }
        b.wings(
            dt,
            if self.state == Intercepting {
                36.
            } else {
                27. + b.tint * 3.
            },
            1.,
            0.,
        );
    }
}

#[derive(Resource, Debug)]
struct WildlifeState {
    birds: Vec<BirdAgent>,
    butterflies: Vec<Butterfly>,
    dragonflies: Vec<Dragonfly>,
    player: Option<Vec2>,
    birds_mat: Handle<WildlifeMat>,
    butterflies_mat: Handle<WildlifeMat>,
    dragonflies_mat: Handle<WildlifeMat>,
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

fn spawn_initial_insects(clump: Option<&Image>) -> (Vec<Butterfly>, Vec<Dragonfly>) {
    let mut rng = Rng(0x7F31_9A25);
    let mut butterflies = Vec::with_capacity(BUTTERFLY_COUNT);
    for i in 0..BUTTERFLY_COUNT {
        let mut home = if i < 16 {
            Vec2::new(-58., 42.)
                + Vec2::new(0.629, -0.778) * rng.range(4.2, 15.5)
                + Vec2::new(0.778, 0.629) * rng.range(-7.5, 7.5)
        } else {
            Vec2::new(rng.range(-48., 26.), rng.range(-64., 24.))
        };
        let river = river_center(home.y);
        let width = river_half_width(home.y);
        if (home.x - river).abs() < width + 6. {
            home.x = river + (home.x - river).signum() * (width + rng.range(10., 24.));
        }
        // Search expanding rings once. Each butterfly keeps a small local route.
        let cell = (home / 0.68).floor();
        let mut flowers = Vec::with_capacity(10);
        'search: for r in 0..=32i32 {
            for z in -r..=r {
                for x in -r..=r {
                    if x.abs().max(z.abs()) != r {
                        continue;
                    }
                    if let Some(f) = Flower::from_cell(cell + Vec2::new(x as f32, z as f32), clump)
                    {
                        flowers.push(f);
                        if flowers.len() == 10 {
                            break 'search;
                        }
                    }
                }
            }
        }
        if flowers.is_empty() {
            continue;
        }
        let flower = i % flowers.len();
        butterflies.push(Butterfly {
            body: Insect::new(&mut rng, home, 0.15),
            flowers,
            flower,
            state: ButterflyState::ForagingFlight,
            timer: 0.,
            cooldown: 0.,
            escape: Vec2::ZERO,
        });
    }
    let mut dragonflies = Vec::with_capacity(DRAGONFLY_COUNT);
    for i in 0..DRAGONFLY_COUNT {
        let z = -88. + i as f32 * 105. / DRAGONFLY_COUNT as f32 + rng.range(-4., 4.);
        let side = if i % 2 == 0 { -1. } else { 1. };
        let home = Vec2::new(river_center(z) + side * river_half_width(z) * 0.82, z);
        dragonflies.push(Dragonfly {
            body: Insect::new(&mut rng, home, 0.13),
            state: DragonflyState::Patrolling,
            home,
            side,
            beat: rng.range(0., TAU),
            timer: rng.range(0.6, 5.),
            target: Vec3::ZERO,
            perch_next: i % 3 != 0,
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
        .add_systems(Update, update_wildlife.after(super::woods::update));
    }
}

fn setup_wildlife(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<WildlifeMat>>,
    weather: Res<WeatherState>,
    field: Res<super::field::LocalField>,
    images: Res<Assets<Image>>,
) {
    let birds = spawn_initial_birds();
    let (butterflies, dragonflies) = spawn_initial_insects(images.get(&field.clump_tex));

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
        Name::new("Valley bird flocks"),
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
        player: None,
        birds_mat,
        butterflies_mat,
        dragonflies_mat,
    });
}

fn upload_insects<'a>(
    uniforms: &mut WildlifeUniforms,
    insects: impl Iterator<Item = &'a Insect>,
    lighting: Vec4,
    sky: Vec4,
    anim: Vec4,
) {
    uniforms.lighting = lighting;
    uniforms.sky_state = sky;
    uniforms.anim = anim;
    for (i, b) in insects.enumerate() {
        uniforms.pos_scale[i] = b.pos.extend(b.scale * b.visibility);
        uniforms.fwd_bank[i] = b.fwd.extend(0.);
        uniforms.wing_style[i] = Vec4::new(b.phase, b.amplitude, b.tint, b.rest);
    }
}

#[allow(clippy::too_many_arguments)]
fn update_wildlife(
    time: Res<Time>,
    state: Res<SceneState>,
    wind: Res<WindField>,
    weather: Res<WeatherState>,
    cam: Single<&Transform, With<DownsCamera>>,
    woods: Res<super::woods::Woods>,
    images: Res<Assets<Image>>,
    reeds: Query<(&Transform, &MeshMaterial3d<super::river_life::RiverLifeMat>)>,
    river_mats: Res<Assets<super::river_life::RiverLifeMat>>,
    mut wildlife: ResMut<WildlifeState>,
    mut mats: ResMut<Assets<WildlifeMat>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = wind.time;
    let tod = state.time_of_day();
    let strength = wind.strength * weather.wind_boost();
    let old = wildlife.player.replace(cam.translation.xz());
    let sprint = old.is_some_and(|p| {
        let speed = p.distance(cam.translation.xz()) / dt.max(0.001);
        (8.0..=16.5).contains(&speed)
    });
    let c = Conditions {
        phase: state.day_phase,
        daylight: tod.day,
        rain: weather.rain_intensity,
        cloud: weather.overcast,
        wind: wind.main_dir * strength,
        player: cam.translation,
        sprint,
    };
    let shade = images.get(&woods.shade);
    if old.is_none() {
        for b in &mut wildlife.birds {
            b.choose_roost(woods.planting(), c);
        }
        for b in &mut wildlife.butterflies {
            b.visit_next(shade, c.player);
        }
    }
    let flock: [Vec3; BIRD_COUNT] = std::array::from_fn(|i| wildlife.birds[i].pos);
    for b in &mut wildlife.birds {
        b.step(dt, t, c, &flock);
    }
    for b in &mut wildlife.butterflies {
        let root = b.flowers[b.flower].root;
        let local = breeze_at(&wind, &images, root);
        let gust = strength * (1. + 0.5 * local.z);
        b.step(
            dt,
            t,
            c,
            gust,
            shade,
            local * Vec3::new(strength, strength, 1.),
        );
    }
    let rivals: [(Vec3, Vec3); DRAGONFLY_COUNT] = std::array::from_fn(|i| {
        let b = &wildlife.dragonflies[i].body;
        (b.pos, b.vel)
    });
    for d in &mut wildlife.dragonflies {
        // The river streams in strips. Only query a real cattail when a hunt can end on one.
        let mut reed = None;
        if (d.state == DragonflyState::Intercepting && d.perch_next)
            || d.state == DragonflyState::Perching
        {
            let mut best = 14. * 14.;
            for (tf, mat) in &reeds {
                let dist = tf.translation.xz().distance_squared(d.home);
                if dist < best && river_mats.get(&mat.0).is_some_and(|m| m.sun_kind.w == 1.) {
                    best = dist;
                    let tip = tf.transform_point(at(Vec2::from_angle(0.6) * 0.30, 1.42));
                    let root = tf.translation.xz();
                    let seed = super::fract_gl(root.dot(Vec2::new(0.271, 0.522)));
                    let flutter = (tip.dot(Vec3::new(4.5, 1.8, 3.7)) - t * 3.4 + seed * TAU).sin();
                    let sway = breeze_at(&wind, &images, root).xy()
                        * wind.strength
                        * 0.15
                        * (0.76 + 0.24 * flutter);
                    reed = Some(tip + at(sway, -sway.length() * 0.22));
                }
            }
        }
        let gust = strength * (1. + 0.5 * breeze_at(&wind, &images, d.body.pos.xz()).z);
        d.step(dt, c, gust, reed, &rivals);
    }

    let lighting = tod.light_dir.extend(tod.day * weather.day_factor());
    let cover = weather.cloud_cover(0.47 + 0.06 * (t * 0.025).sin());
    let sky = Vec4::new(state.drift.x, state.drift.y, cover, strength);
    let anim = |kind| Vec4::new(t, kind, c.rain, c.cloud);
    if let Some(m) = mats.get_mut(&wildlife.birds_mat) {
        m.uniforms.lighting = lighting;
        m.uniforms.sky_state = sky;
        m.uniforms.anim = anim(0.);
        for (i, b) in wildlife.birds.iter().enumerate() {
            m.uniforms.pos_scale[i] = b.pos.extend(b.scale);
            m.uniforms.fwd_bank[i] = b.fwd.extend(b.bank);
            m.uniforms.wing_style[i] = Vec4::new(b.flap_phase, b.effort, b.tint, b.fold);
        }
    }
    if let Some(m) = mats.get_mut(&wildlife.butterflies_mat) {
        upload_insects(
            &mut m.uniforms,
            wildlife.butterflies.iter().map(|b| &b.body),
            lighting,
            sky,
            anim(1.),
        );
    }
    if let Some(m) = mats.get_mut(&wildlife.dragonflies_mat) {
        upload_insects(
            &mut m.uniforms,
            wildlife.dragonflies.iter().map(|d| &d.body),
            lighting,
            sky,
            anim(2.),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::{PHASE_DAWN, PHASE_DUSK, PHASE_NIGHT, eval_time_of_day};
    use super::*;

    fn clear(phase: f32) -> Conditions {
        Conditions {
            phase,
            daylight: eval_time_of_day(phase).day,
            rain: 0.,
            cloud: 0.,
            wind: Vec2::X,
            player: Vec3::splat(500.),
            sprint: false,
        }
    }

    #[test]
    fn roost_startle_recovery_dawn_climb_and_rain_return() {
        use BirdState::*;
        let mut b = spawn_initial_birds().remove(0);
        let mut c = clear(PHASE_NIGHT);
        let tree = Vec3::new(-59., terrain_height(Vec2::new(-59., 28.)), 28.);
        b.choose_roost([(tree, 2.65, 1.18)].into_iter(), c);
        assert_eq!(b.state, Roosting);
        assert!(b.pos.xz().distance(tree.xz()) < 3. && b.pos.y > tree.y + 6.);
        c.player = tree + Vec3::Y * 1.75;
        b.step(0.05, 0., c, &[]);
        assert_eq!(b.state, Roosting);
        c.sprint = true;
        for i in 0..12 {
            b.step(0.05, i as f32 * 0.05, c, &[]);
        }
        assert_eq!(b.state, StartledFlee);
        assert!(b.effort > 0.95 && b.pos.y > b.roost.y + 2.);
        c.sprint = false;
        for i in 0..240 {
            b.step(0.05, i as f32 * 0.05, c, &[]);
        }
        assert_eq!(b.state, Roosting);
        assert_eq!(b.pos, b.roost);
        b.thirst = 0.;
        b.step(0.05, 13., clear(PHASE_DAWN), &[]);
        assert_eq!(b.state, DawnForaging);
        for i in 0..360 {
            b.step(0.05, i as f32 * 0.05, clear(0.16), &[]);
        }
        assert_eq!(b.state, ThermalSoaring);
        assert!((BIRD_MIN_ALT..=BIRD_MAX_ALT).contains(&b.pos.y));
        b.step(0.05, 19., clear(PHASE_DUSK), &[]);
        assert_eq!(b.state, DuskReturn);
        let rain = Conditions {
            rain: 0.9,
            ..clear(0.16)
        };
        for i in 0..410 {
            b.step(0.05, i as f32 * 0.05, rain, &[]);
        }
        assert_eq!(b.state, Roosting);
        assert_eq!(b.effort, 0.);
    }

    #[test]
    fn thermal_bank_and_effort_follow_velocity_through_climb_and_glide() {
        let mut birds = spawn_initial_birds();
        assert_eq!(birds.len(), BIRD_COUNT);
        for b in &mut birds {
            b.thirst = 0.;
            let mut climbed = false;
            let mut glided = false;
            for i in 0..400 {
                b.step(0.05, i as f32 * 0.05, clear(0.16), &[]);
                assert!((BIRD_MIN_ALT..=BIRD_MAX_ALT).contains(&b.pos.y));
                assert!(b.fwd.is_normalized() && b.bank.abs() <= 0.881);
                climbed |= b.vel.y > 1. && b.effort > 0.28;
                glided |= b.vel.y < -1. && b.effort < 0.01 && b.bank * b.circulation > 0.08;
            }
            assert!(climbed && glided);
        }
    }

    #[test]
    fn river_drink_reaches_water_and_rejoins_flock() {
        let mut b = spawn_initial_birds().remove(0);
        b.thirst = 1.;
        let mut drank = false;
        for i in 0..420 {
            b.step(0.05, i as f32 * 0.05, clear(0.16), &[]);
            if b.state == BirdState::RiverSkimming && b.pos.y < 0.8 {
                assert!((b.pos.x - river_center(b.pos.z)).abs() < river_half_width(b.pos.z));
                drank = true;
            }
        }
        assert!(drank && b.thirst < 0.4);
        assert_eq!(b.state, BirdState::ThermalSoaring);
        assert!(b.pos.y > BIRD_MIN_ALT);
    }

    #[test]
    fn butterflies_find_blooms_feed_dart_and_hide() {
        use ButterflyState::*;
        let (mut butterflies, _) = spawn_initial_insects(None);
        assert_eq!(butterflies.len(), BUTTERFLY_COUNT);
        let mut c = clear(0.16);
        for b in &mut butterflies {
            assert!(b.flowers.len() > 1);
            assert_eq!(b.state, ForagingFlight);
            for i in 0..420 {
                b.step(0.05, i as f32 * 0.05, c, 1., None, Vec3::ZERO);
                if b.state == NectarFeeding {
                    break;
                }
            }
            assert_eq!(b.state, NectarFeeding);
            let bloom = b.flowers[b.flower];
            assert!(b.body.pos.distance(bloom.head(0., Vec3::ZERO, 0.)) < 0.18);
            for i in 0..10 {
                b.step(0.05, i as f32 * 0.05, c, 1., None, Vec3::ZERO);
            }
            assert!(b.body.rest > 0.95);
        }
        let b = &mut butterflies[0];
        c.player = b.body.pos + Vec3::X * 0.8;
        for i in 0..15 {
            b.step(0.05, i as f32 * 0.05, c, 1., None, Vec3::ZERO);
        }
        assert_eq!(b.state, StartledDart);
        assert!(b.body.pos.distance(c.player) > 3.);
        for (weather, gust) in [
            (Conditions { rain: 0.26, ..c }, 1.),
            (Conditions { cloud: 0.82, ..c }, 1.),
            (c, 1.8),
            (clear(PHASE_NIGHT), 1.),
        ] {
            for i in 0..24 {
                b.step(0.05, i as f32 * 0.05, weather, gust, None, Vec3::ZERO);
            }
            assert_eq!(b.state, Sheltering);
            assert_eq!(b.body.visibility, 0.);
            b.step(0.05, 0., clear(0.16), 1., None, Vec3::ZERO);
            assert_eq!(b.state, ForagingFlight);
        }
    }

    #[test]
    fn dragonfly_holds_position_leads_intruder_lands_and_shelters() {
        use DragonflyState::*;
        let (_, mut dragons) = spawn_initial_insects(None);
        assert_eq!(dragons.len(), DRAGONFLY_COUNT);
        let d = &mut dragons[0];
        let c = clear(0.16);
        assert_eq!(d.state, Patrolling);
        d.timer = 0.5;
        for _ in 0..12 {
            d.step(0.05, c, 1., None, &[]);
        }
        assert_eq!(d.state, Hovering);
        let p = d.body.pos;
        for _ in 0..5 {
            d.step(0.05, c, 1., None, &[]);
        }
        assert_eq!(p, d.body.pos);
        let rival = p + Vec3::X * 2.;
        d.step(0.05, c, 1., None, &[(rival, Vec3::Z)]);
        assert_eq!(d.state, Intercepting);
        assert!(d.target.z > rival.z);
        d.perch_next = true;
        let tip = p + Vec3::Y;
        for _ in 0..32 {
            d.step(0.05, c, 1., Some(tip), &[]);
        }
        assert_eq!(d.state, Perching);
        assert_eq!(d.body.pos, tip);
        d.step(0.05, Conditions { rain: 0.4, ..c }, 1., None, &[]);
        assert_eq!(d.state, Sheltering);
        d.step(0.05, clear(PHASE_NIGHT), 1., None, &[]);
        assert_eq!(d.body.visibility, 0.);
        d.step(0.05, c, 1., None, &[]);
        assert_eq!(d.state, Patrolling);
    }

    #[test]
    fn continuous_day_cycle_returns_the_flock_and_reopens_the_meadow() {
        let mut birds = spawn_initial_birds();
        let (mut butterflies, mut dragonflies) = spawn_initial_insects(None);
        let dt = 0.05;
        let steps = (super::super::DAY_CYCLE_SECS / dt) as usize;
        let mut saw_midnight = false;
        let mut saw_dawn = false;
        let started = std::time::Instant::now();
        for tick in 0..=steps {
            let t = tick as f32 * dt;
            let phase = (t / super::super::DAY_CYCLE_SECS).fract();
            let c = clear(phase);
            let flock: [Vec3; BIRD_COUNT] = std::array::from_fn(|i| birds[i].pos);
            for b in &mut birds {
                b.step(dt, t, c, &flock);
                assert!(b.pos.is_finite() && b.fwd.is_normalized());
            }
            for b in &mut butterflies {
                b.step(dt, t, c, 1., None, Vec3::X * 0.32);
            }
            let rivals: [(Vec3, Vec3); DRAGONFLY_COUNT] = std::array::from_fn(|i| {
                let b = &dragonflies[i].body;
                (b.pos, b.vel)
            });
            for d in &mut dragonflies {
                d.step(dt, c, 1., None, &rivals);
            }
            if (0.66..0.68).contains(&phase) {
                assert!(birds.iter().all(|b| b.state == BirdState::Roosting));
                assert!(butterflies.iter().all(|b| b.body.visibility == 0.));
                assert!(dragonflies.iter().all(|d| d.body.visibility == 0.));
                saw_midnight = true;
            }
            if (0.91..0.92).contains(&phase) {
                assert!(birds.iter().any(|b| b.state == BirdState::DawnForaging));
                assert!(butterflies.iter().all(|b| b.body.visibility > 0.9));
                assert!(dragonflies.iter().all(|d| d.body.visibility > 0.9));
                saw_dawn = true;
            }
        }
        assert!(saw_midnight && saw_dawn);
        println!(
            "bird and insect simulation mean {:.3} ms/step",
            started.elapsed().as_secs_f64() * 1000. / (steps + 1) as f64
        );
    }
}
