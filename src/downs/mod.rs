//! Mega-scale rolling grassland scene:
//! Smooth long-wavelength hills, sweeping distant highland mountain ranges (0.5-6.8 km),
//! wide meandering river, reflective rain puddles, pre-baked local height/clump field,
//! 6-species GPU-instanced opaque meadow flora, and live 2D spatial wind simulation.

pub mod audio;
pub mod coast;
pub mod deck_study;
pub mod fauna;
pub mod field;
pub mod fireflies;
pub mod grass;
pub mod lens_flare;
pub mod menu;
pub mod menu_art;
pub mod player;
pub mod quality;
pub mod river_life;
pub mod rescue;
mod ferry;
pub mod survey;
pub mod understory;
pub mod weather;
pub mod wildlife;
pub mod wind;
pub mod woods;

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    input::mouse::AccumulatedMouseMotion,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::{
        render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
        view::{
            ColorGrading,
            screenshot::{Screenshot, save_to_disk},
        },
    },
    shader::ShaderRef,
    window::{CursorGrabMode, CursorOptions},
};

/// Shared IEEE-754 float32 -> float16 bit conversion (used by `field.rs` and `wind.rs`).
#[inline]
pub fn f32_to_f16_bits(val: f32) -> u16 {
    let bits = val.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mant = bits & 0x007f_ffff;
    if exp <= 0 {
        sign
    } else if exp >= 31 {
        sign | 0x7c00
    } else {
        sign | ((exp as u16) << 10) | ((mant >> 13) as u16)
    }
}

#[inline]
fn fract_gl(x: f32) -> f32 {
    x - x.floor()
}

#[inline]
fn hash21(p: Vec2) -> f32 {
    // Exact WGSL fract(x) = x - floor(x) (Rust/glam .fract() uses trunc(), which broke negative X/Z heights!).
    let q = Vec2::new(fract_gl(p.x * 127.1), fract_gl(p.y * 311.7));
    let d = q.dot(q + Vec2::splat(34.345));
    fract_gl(d * (q.x + q.y))
}

#[inline]
fn snoise(p: Vec2) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash21(i);
    let b = hash21(i + Vec2::new(1.0, 0.0));
    let c = hash21(i + Vec2::new(0.0, 1.0));
    let d = hash21(i + Vec2::new(1.0, 1.0));
    let lo = a + (b - a) * u.x;
    let hi = c + (d - c) * u.x;
    (lo + (hi - lo) * u.y) * 2.0 - 1.0
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn fbm2(p: Vec2) -> f32 {
    0.65 * snoise(p) + 0.35 * snoise(p * 2.07 + Vec2::new(7.1, -3.4))
}

#[inline]
pub fn river_center(z: f32) -> f32 {
    44.0 * (z * 0.0068 + 0.35).sin() + 19.0 * (z * 0.0155 - 0.8).sin()
}

#[inline]
pub fn river_half_width(z: f32) -> f32 {
    14.0 + 4.2 * (z * 0.011 + 1.2).sin()
}

/// Inner valley rolling downs + river channel + puddles (exact mirror of `downs_base_height` in WGSL).
fn downs_base_height(p: Vec2) -> f32 {
    let warp = Vec2::new(
        snoise(p * 0.0028 + Vec2::new(3.1, 7.4)),
        snoise(p * 0.0028 + Vec2::new(19.7, 11.2)),
    ) * 62.0;
    let q = p + warp;
    let mut h = 21.0 * snoise(q * 0.0036)
        + 8.5 * snoise(q * 0.0082 + Vec2::new(7.3, -5.1))
        + 2.4 * snoise(q * 0.0165 + Vec2::new(-4.1, 9.2));
    h += 13.5;

    let rx = river_center(p.y);
    let rw = river_half_width(p.y);
    let dx = (p.x - rx).abs();
    let valley = smoothstep(rw * 1.15, rw + 88.0, dx);
    let channel = smoothstep(rw * 0.58, rw * 1.22, dx);
    let bed_depth = -2.2 - 0.65 * (1.0 - smoothstep(0.0, rw * 0.65, dx));
    let floodplain = 1.05 + 0.45 * snoise(p * 0.016 + Vec2::new(2.4, -3.1));
    let upland = floodplain.lerp(h.max(2.2), valley * valley);
    let mut y = bed_depth.lerp(upland, channel);

    let bench = smoothstep(rw * 1.35, rw * 2.0, dx) * (1.0 - smoothstep(1.6, 5.8, y));
    let puddle_n = snoise(p * 0.042 + Vec2::new(31.4, -14.8));
    let puddle_dip = smoothstep(0.24, 0.72, puddle_n) * bench;
    y -= puddle_dip * 0.72;
    y
}

/// Exact Rust mirror of `mountain_relief` in `downs_mountains.wgsl` (`0.0` everywhere within 560 m).
pub fn mountain_relief(world_xz: Vec2) -> f32 {
    let dist = world_xz.length();
    if dist <= 560.0 {
        return 0.0;
    }
    let dir = world_xz / dist;

    let open_gap = smoothstep(-0.35, 0.85, dir.dot(Vec2::new(0.35, 0.94).normalize()));
    let az_var = 0.55 + 0.55 * fbm2(dir * 2.4 + Vec2::new(1.7, -2.3));
    let massif_env = 1.0_f32.lerp(0.32, open_gap) * az_var;

    let foothills = smoothstep(560.0, 1450.0, dist) * 155.0;
    let escarpment = smoothstep(1150.0, 3000.0, dist) * 460.0;
    let spine = smoothstep(2500.0, 5600.0, dist) * 560.0;

    let p_in = world_xz * 0.00078;
    // Matches WGSL column-major mat2x2(vec2(0.82, -0.57), vec2(0.57, 0.82)) * p_in
    let strike = Vec2::new(
        0.82 * p_in.x + 0.57 * p_in.y,
        -0.57 * p_in.x + 0.82 * p_in.y,
    );
    let mut p = strike * Vec2::new(0.78, 1.32);
    p += Vec2::new(fbm2(p * 0.52), fbm2(p * 0.52 + Vec2::new(5.2, 1.3))) * 0.46;

    let mut sum = 0.0f32;
    let mut amp = 0.52f32;
    let mut freq = 1.0f32;
    let mut weight = 1.0f32;
    for _ in 0..5 {
        let mut n = 1.0 - snoise(p * freq).abs();
        n = n * n * weight;
        weight = (n * 1.95).clamp(0.0, 1.0);
        sum += n * amp;
        freq *= 2.08;
        amp *= 0.48;
    }

    let v = snoise(p_in * 0.72 + Vec2::new(11.3, -4.7)).abs();
    let carve = (-v * 4.2).exp() * 0.38;
    let ridge = (sum - carve).max(0.0);

    ridge * (foothills + escarpment + spine) * massif_env
}

/// Inland component of the unified WGSL mountain heightfield.
fn inland_height(world_xz: Vec2) -> f32 {
    let dist = world_xz.length();
    let relief = mountain_relief(world_xz);
    if dist >= 1500.0 {
        return 4.0 + relief;
    }
    let base = downs_base_height(world_xz);
    let downs_fade = 1.0 - smoothstep(650.0, 1500.0, dist);
    4.0_f32.lerp(base, downs_fade) + relief
}

/// Blend the land into deep water along the north, east, and west island edges.
/// The southern edge remains the authored estuary coastline in `apply_coastal_shelf`.
#[inline]
fn apply_outer_island_edge(p: Vec2, height: f32) -> f32 {
    let edge_distance = p.length() + 103.0*(p.x*0.003+p.y*0.002).sin() + 43.0*(p.y*0.009-p.x*0.005).cos();
    let ocean = smoothstep(5450.0, 6050.0, edge_distance);
    height.lerp(-12.0, ocean)
}

/// Curved southern island coastline Z-coordinate for a given world X.
/// Sheltered crescent sandy cove around x ≈ 15 m (shoreline at z ≈ 360..374 m),
/// sweeping seaward into rocky granite headlands on the west (x < -75 m) and east (x > 115 m).
#[inline]
pub fn coastal_shore_z(x: f32) -> f32 {
    let bay_dx = (x - 15.0) / 145.0;
    let cove_arc = 358.0 + 36.0 * smoothstep(0.0, 1.35, bay_dx * bay_dx);
    let wobble = 9.0 * (x * 0.017 + 0.6).sin() + 4.5 * (x * 0.041 - 1.3).sin();
    // Broad promontories outside the playable inlet. Preserve the estuary exactly.
    let outer = smoothstep(360.0, 1550.0, x.abs());
    let headland = 440.0 + 265.0*(x*0.0023).sin() + 115.0*(x*0.0057+1.0).sin() + 48.0*(x*0.011).cos();
    cove_arc + wobble + outer*headland
}

/// Apply southern island coastline shelf for `z > 290 m`.
/// Strictly identity (`base_h`) everywhere for `z <= 290 m` so inland overlook,
/// river, grove, wildlife, trees, and existing tests (`z <= 280 m`) are 100.0% untouched.
#[inline]
pub fn apply_coastal_shelf(p: Vec2, base_h: f32) -> f32 {
    if p.y <= 290.0 {
        return base_h;
    }
    let shore_z = coastal_shore_z(p.x);
    let dz = p.y - shore_z;

    let blend_in = smoothstep(290.0, shore_z - 34.0, p.y);

    let back_d = (-dz).max(0.0);
    let sea_d = dz.max(0.0);
    let beach_up = back_d * 0.052 + 0.00045 * back_d * back_d;
    let near_bed = (-sea_d * 0.048 - 0.00018 * sea_d * sea_d).max(-12.0);
    let seabed = near_bed.lerp(-12.0, smoothstep(75.0, 280.0, sea_d));
    let mut coast_y = if dz < 0.0 { beach_up } else { seabed };

    let bar_n = snoise(p * 0.028 + Vec2::new(6.3, -4.1));
    let bar_mask = smoothstep(-32.0, -4.0, dz) * (1.0 - smoothstep(45.0, 140.0, dz));
    coast_y += bar_n * 0.22 * bar_mask;

    // Widening river mouth / estuary channel connecting the meandering river smoothly into the bay.
    let rx = river_center(p.y);
    let mouth_t = smoothstep(292.0, shore_z - 6.0, p.y);
    let estuary_w = river_half_width(p.y) + 46.0 * mouth_t * mouth_t;
    let mouth_dx = (p.x - rx).abs();
    let mouth_channel = (1.0 - smoothstep(estuary_w * 0.45, estuary_w * 1.15, mouth_dx))
        * (1.0 - smoothstep(-2.0, 26.0, dz));
    let mouth_bed = (-1.65 - 0.45 * (1.0 - smoothstep(0.0, estuary_w * 0.5, mouth_dx)))
        .lerp(-0.45, smoothstep(-18.0, 6.0, dz));
    coast_y = coast_y.lerp(coast_y.min(mouth_bed), mouth_channel * 0.85);

    // Western rocky headland shelf & shallow recessed tide-pool basins (x ≈ -145..-36 m).
    let west_rock = smoothstep(-32.0, -82.0, p.x) * (1.0 - smoothstep(-165.0, -230.0, p.x));
    let shelf_band = smoothstep(-24.0, -6.0, dz) * (1.0 - smoothstep(10.0, 28.0, dz));
    if west_rock > 0.001 && shelf_band > 0.001 {
        let pool_n = snoise(p * 0.13 + Vec2::new(11.4, -7.8));
        let pool_dip = smoothstep(0.18, 0.72, pool_n);
        let rock_shelf =
            (0.38 - 0.56 * pool_dip) + 0.18 * snoise(p * 0.055 + Vec2::new(-3.2, 5.1));
        coast_y = coast_y.lerp(rock_shelf, west_rock * shelf_band * 0.72);
    }
    let west_bluff = west_rock * smoothstep(-8.0, -48.0, dz);
    coast_y += west_bluff * 4.2;

    base_h.lerp(coast_y, blend_in)
}

/// Unified land and seabed height, matching `mountain_height` in WGSL.
#[inline]
pub fn mountain_height(world_xz: Vec2) -> f32 {
    if world_xz.y > 1600.0 || world_xz.length_squared() >= 6200.0 * 6200.0 {return -12.0;}
    if world_xz.y > 290.0 && world_xz.y >= coastal_shore_z(world_xz.x)-34.0 && world_xz.length_squared()<5200.0*5200.0 {return apply_coastal_shelf(world_xz,0.0);}
    apply_outer_island_edge(
        world_xz,
        apply_coastal_shelf(world_xz, inland_height(world_xz)),
    )
}

/// Unified world-locked heightfield matching `downs_terrain.wgsl` bit-for-bit.
/// Identical to the rolling downs valley everywhere for `z <= 280 m`, rises into the
/// highlands outside 560 m, and transitions smoothly to the southern island beach & seabed for `z > 290 m`.
pub fn terrain_height(p: Vec2) -> f32 {
    mountain_height(p)
}

/// Signed puddle water depth (>0 inside standing rainwater, <0 dry).
pub fn puddle_depth(p: Vec2, y: f32) -> f32 {
    if p.y > 285.0 {
        return -1.0;
    }
    let rx = river_center(p.y);
    let rw = river_half_width(p.y);
    let dx = (p.x - rx).abs();
    let bench = smoothstep(rw * 1.30, rw * 1.95, dx) * (1.0 - smoothstep(rw + 62.0, rw + 86.0, dx));
    let pn = snoise(p * 0.042 + Vec2::new(31.4, -14.8));
    let basin = smoothstep(0.28, 0.68, pn) * bench;
    if basin < 0.01 {
        return -1.0;
    }
    let level = 0.88 + 0.16 * snoise(p * 0.012 + Vec2::new(5.0, 9.0));
    (level - y) * basin
}

pub const DAY_CYCLE_SECS: f32 = 240.0;
pub const PHASE_MORNING: f32 = 0.00;
pub const PHASE_SUNSET: f32 = 0.34;
pub const PHASE_DUSK: f32 = 0.48;
pub const PHASE_NIGHT: f32 = 0.67;
pub const PHASE_DAWN: f32 = 0.87;

#[derive(Clone, Copy, Debug)]
pub struct TimeOfDaySample {
    pub light_dir: Vec3,
    pub moon_dir: Vec3,
    pub day: f32,
    pub twilight: f32,
    pub dawn_glow: f32,
    pub moon_vis: f32,
    pub golden_hour: bool,
    pub phase_name: &'static str,
}

/// Evaluate continuous time-of-day lighting, sun/moon arc, and atmospheric factors for `day_phase` in `[0, 1)`.
/// `0.00` = bright late-morning sun (exact baseline Day), `0.34` = golden sunset (exact baseline Sunset),
/// `0.48` = violet twilight, `0.67` = moonlit starry night, `0.87` = soft pink dawn, wrapping smoothly at `1.0`.
pub fn eval_time_of_day(day_phase: f32) -> TimeOfDaySample {
    struct TodKey {
        phase: f32,
        sun: Vec3,
        day: f32,
        twilight: f32,
        dawn: f32,
    }
    const KEYS: [TodKey; 9] = [
        TodKey {
            phase: 0.00,
            sun: Vec3::new(0.68, 0.57, -0.55),
            day: 1.00,
            twilight: 0.00,
            dawn: 0.00,
        },
        TodKey {
            phase: 0.16,
            sun: Vec3::new(0.62, 0.68, -0.40),
            day: 1.00,
            twilight: 0.00,
            dawn: 0.00,
        },
        TodKey {
            phase: 0.34,
            sun: Vec3::new(0.64, 0.165, -0.75),
            day: 1.00,
            twilight: 0.00,
            dawn: 0.00,
        },
        TodKey {
            phase: 0.48,
            sun: Vec3::new(0.58, 0.075, -0.81),
            day: 0.30,
            twilight: 1.00,
            dawn: 0.00,
        },
        TodKey {
            phase: 0.57,
            sun: Vec3::new(0.50, 0.025, -0.86),
            day: 0.00,
            twilight: 0.25,
            dawn: 0.00,
        },
        TodKey {
            phase: 0.67,
            sun: Vec3::new(0.42, 0.015, -0.90),
            day: 0.00,
            twilight: 0.00,
            dawn: 0.00,
        },
        TodKey {
            phase: 0.78,
            sun: Vec3::new(0.64, 0.025, -0.76),
            day: 0.00,
            twilight: 0.28,
            dawn: 0.20,
        },
        TodKey {
            phase: 0.87,
            sun: Vec3::new(0.76, 0.165, -0.63),
            day: 0.72,
            twilight: 0.32,
            dawn: 1.00,
        },
        TodKey {
            phase: 1.00,
            sun: Vec3::new(0.68, 0.57, -0.55),
            day: 1.00,
            twilight: 0.00,
            dawn: 0.00,
        },
    ];

    let p = day_phase.rem_euclid(1.0);
    let mut seg = 0usize;
    while seg + 1 < KEYS.len() - 1 && p >= KEYS[seg + 1].phase {
        seg += 1;
    }
    let a = &KEYS[seg];
    let b = &KEYS[seg + 1];
    let span = (b.phase - a.phase).max(1e-5);
    let t = ((p - a.phase) / span).clamp(0.0, 1.0);
    let s = t * t * (3.0 - 2.0 * t);

    let sun_dir = a.sun.normalize().lerp(b.sun.normalize(), s).normalize();
    let day = a.day + (b.day - a.day) * s;
    let twilight = a.twilight + (b.twilight - a.twilight) * s;
    let dawn_glow = a.dawn + (b.dawn - a.dawn) * s;

    // Moon rises across twilight, arcs across the upper night sky above the highland ridge, and sets at dawn.
    let nt = ((p - 0.42) / 0.48).clamp(0.0, 1.0);
    let moon_dir = Vec3::new(
        0.20 + 0.42 * nt,
        0.08 + 0.195 * (nt * std::f32::consts::PI).sin(),
        -0.95 + 0.20 * nt,
    )
    .normalize();
    let moon_vis = smoothstep(0.42, 0.54, p) * (1.0 - smoothstep(0.79, 0.90, p));
    let moon_light_blend = smoothstep(0.49, 0.56, p) * (1.0 - smoothstep(0.76, 0.83, p));
    let light_dir = sun_dir.lerp(moon_dir, moon_light_blend).normalize();

    let golden_hour = (0.26..=0.52).contains(&p) || (0.81..=0.93).contains(&p);
    let phase_name = if p < 0.11 || p >= 0.94 {
        "Morning"
    } else if p < 0.27 {
        "Afternoon"
    } else if p < 0.42 {
        "Sunset"
    } else if p < 0.55 {
        "Twilight"
    } else if p < 0.81 {
        "Night"
    } else {
        "Dawn"
    };

    TimeOfDaySample {
        light_dir,
        moon_dir,
        day,
        twilight,
        dawn_glow,
        moon_vis,
        golden_hour,
        phase_name,
    }
}

/// Optional `[T]` instant phase skip: Morning -> Sunset -> Dusk -> Night -> Morning.
pub fn next_time_phase(current: f32) -> f32 {
    let p = current.rem_euclid(1.0);
    if p < PHASE_SUNSET - 0.02 {
        PHASE_SUNSET
    } else if p < PHASE_DUSK - 0.02 {
        PHASE_DUSK
    } else if p < PHASE_NIGHT - 0.02 {
        PHASE_NIGHT
    } else {
        PHASE_MORNING
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct DownsTerrainMat {
    #[texture(12)]
    pub sky_radiance: Handle<Image>,
    #[uniform(0)]
    pub lighting: Vec4,
    #[uniform(1)]
    pub sky_state: Vec4,
    #[uniform(2)]
    pub focus: Vec4,
    #[texture(3)]
    #[sampler(4)]
    pub clouds: Handle<Image>,
    #[texture(5)]
    pub pebbles: Handle<Image>,
    #[texture(6)]
    pub turf: Handle<Image>,
    #[texture(7)]
    pub wind: Handle<Image>,
    #[texture(8)]
    pub soil: Handle<Image>,
    #[texture(9)]
    pub litter: Handle<Image>,
    #[texture(10)]
    pub clump: Handle<Image>,
    #[texture(11)]
    pub woods: Handle<Image>,
    #[uniform(13)]
    pub weather_info: Vec4,
}
impl Material for DownsTerrainMat {
    fn vertex_shader() -> ShaderRef {
        "downs_terrain.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "downs_terrain.wgsl".into()
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct DownsMountainsMat {
    #[uniform(0)]
    pub lighting: Vec4,
    #[uniform(1)]
    pub sky_state: Vec4,
    #[uniform(2)]
    pub focus: Vec4,
    #[texture(3)]
    #[sampler(4)]
    pub clouds: Handle<Image>,
    #[uniform(5)]
    pub weather_info: Vec4,
}
impl Material for DownsMountainsMat {
    fn vertex_shader() -> ShaderRef {
        "downs_mountains.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "downs_mountains.wgsl".into()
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

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct DownsWaterMat {
    #[texture(12)]
    pub sky_radiance: Handle<Image>,
    #[uniform(0)]
    pub lighting: Vec4,
    #[uniform(1)]
    pub sky_state: Vec4,
    #[uniform(2)]
    pub focus: Vec4,
    #[texture(3)]
    #[sampler(4)]
    pub clouds: Handle<Image>,
    #[texture(5)]
    pub pebbles: Handle<Image>,
    #[texture(6)]
    pub woods: Handle<Image>,
    #[uniform(7)]
    pub ripple_info: Vec4,
    #[texture(8)]
    pub ripples: Handle<Image>,
    #[uniform(9)]
    pub boulders: [Vec4; river_life::MAX_WATER_BOULDERS],
    #[uniform(10)]
    pub weather_info: Vec4,
}
impl Material for DownsWaterMat {
    fn vertex_shader() -> ShaderRef {
        "downs_water.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "downs_water.wgsl".into()
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct DownsSkyMat {
    #[texture(12)]
    pub sky_radiance: Handle<Image>,
    #[uniform(0)]
    pub lighting: Vec4,
    #[uniform(1)]
    pub sky_state: Vec4,
    #[texture(2)]
    #[sampler(3)]
    pub clouds: Handle<Image>,
    #[uniform(4)]
    pub atmos: Vec4,
    #[uniform(5)]
    pub moon: Vec4,
}
impl Material for DownsSkyMat {
    fn fragment_shader() -> ShaderRef {
        "downs_sky.wgsl".into()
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

#[derive(Component)]
pub struct DownsCamera;
#[derive(Component)]
pub struct FollowSky;
#[derive(Component)]
pub struct HudText;
#[derive(Component)]
pub struct HudStatusPill;

#[derive(Resource)]
pub struct SceneState {
    pub _clouds: Handle<Image>,
    pub sky_radiance: Handle<Image>,
    pub drift: Vec2,
    pub day_phase: f32,
    pub time_locked: bool,
    pub golden_hour: bool,
    pub trail: [Vec4; 4],
    pub trail_idx: usize,
    pub last_step: Vec2,
    pub smoke: bool,
    traverse: bool,
    frame_times: Vec<f32>,
    pub fps_frames: u32,
    pub fps_last: f64,
    pub fps: f64,
    pub samples: u32,
    pub hud_expanded: bool,
}

impl SceneState {
    pub fn time_of_day(&self) -> TimeOfDaySample {
        eval_time_of_day(self.day_phase)
    }

    pub fn advance_time(&mut self, dt: f32) {
        if !self.smoke && !self.time_locked {
            self.day_phase = (self.day_phase + dt / DAY_CYCLE_SECS).rem_euclid(1.0);
        }
        self.golden_hour = self.time_of_day().golden_hour;
    }

    pub fn skip_time_phase(&mut self) {
        self.day_phase = next_time_phase(self.day_phase);
        self.golden_hour = self.time_of_day().golden_hour;
    }
}

fn build_unit_grid(n: usize) -> Mesh {
    let mut pos = Vec::with_capacity((n + 1) * (n + 1));
    let mut idx = Vec::with_capacity(n * n * 6);
    for j in 0..=n {
        let z = (j as f32 / n as f32) * 2.0 - 1.0;
        for i in 0..=n {
            let x = (i as f32 / n as f32) * 2.0 - 1.0;
            pos.push([x, 0.0, z]);
        }
    }
    for j in 0..n {
        for i in 0..n {
            let a = (j * (n + 1) + i) as u32;
            let b = a + (n + 1) as u32;
            idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_indices(Indices::U32(idx))
}

/// Radial polar ring mesh (angular segments x exponential radial rings) for the 0.5-6.8 km mountain backdrop.
fn build_mountain_ring(ang_segs: usize, rad_rings: usize) -> Mesh {
    let mut pos = Vec::with_capacity((ang_segs + 1) * (rad_rings + 1));
    let mut idx = Vec::with_capacity(ang_segs * rad_rings * 6);
    for r in 0..=rad_rings {
        let rt = r as f32 / rad_rings as f32;
        for a in 0..=ang_segs {
            let ang = a as f32 / ang_segs as f32 * std::f32::consts::TAU;
            pos.push([ang, rt, 0.0]);
        }
    }
    let stride = (ang_segs + 1) as u32;
    for r in 0..rad_rings as u32 {
        for a in 0..ang_segs as u32 {
            let i0 = r * stride + a;
            let i1 = i0 + 1;
            let j0 = i0 + stride;
            let j1 = j0 + 1;
            idx.extend([i0, j0, i1, i1, j0, j1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_indices(Indices::U32(idx))
}

fn make_cloud_map(images: &mut Assets<Image>) -> Handle<Image> {
    const N: u32 = 512;
    let periodic = |uv: Vec2| -> f32 {
        let mut value = 0.0;
        for (period, weight) in [(6i32, 0.53f32), (12, 0.27), (24, 0.13), (48, 0.07)] {
            let p = uv * period as f32;
            let i = p.floor().as_ivec2();
            let f = p - p.floor();
            let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
            let sample = |x: i32, y: i32| {
                let q = (i + IVec2::new(x, y)).rem_euclid(IVec2::splat(period));
                let mut n =
                    (q.x as u32).wrapping_mul(374761393) ^ (q.y as u32).wrapping_mul(668265263);
                n = (n ^ (n >> 13)).wrapping_mul(1274126177);
                (n ^ (n >> 16)) as f32 / 2147483648.0 - 1.0
            };
            value += weight
                * sample(0, 0)
                    .lerp(sample(1, 0), u.x)
                    .lerp(sample(0, 1).lerp(sample(1, 1), u.x), u.y);
        }
        (0.5 + value * 0.5).clamp(0.0, 1.0)
    };
    let data = (0..N * N)
        .map(|i| {
            let uv = (UVec2::new(i % N, i / N).as_vec2() + 0.5) / N as f32;
            (periodic(uv) * 255.0).round() as u8
        })
        .collect();
    let mut img = Image::new(
        Extent3d {
            width: N,
            height: N,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    images.add(img)
}

pub(crate) fn load_repeating(assets: &AssetServer, path: &'static str) -> Handle<Image> {
    assets.load_with_settings(path, |s: &mut ImageLoaderSettings| {
        s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
    })
}

pub fn overlook_view() -> Transform {
    let p = Vec2::new(-58.0, 42.0);
    let y = terrain_height(p) + 2.0;
    let target = Vec2::new(18.0, -52.0);
    let ty = terrain_height(target).max(0.0) - 0.5;
    Transform::from_xyz(p.x, y, p.y).looking_at(Vec3::new(target.x, ty, target.y), Vec3::Y)
}

pub fn river_bank_view() -> Transform {
    let z = -8.0;
    let x = river_center(z) - river_half_width(z) - 6.5;
    let y = terrain_height(Vec2::new(x, z)).max(0.5) + 1.65;
    let tz = z - 55.0;
    let tx = river_center(tz) + 2.0;
    Transform::from_xyz(x, y, z).looking_at(Vec3::new(tx, 0.5, tz), Vec3::Y)
}

pub fn wide_ridge_view() -> Transform {
    let p = Vec2::new(-94.0, 68.0);
    let y = terrain_height(p) + 2.8;
    let target = Vec2::new(22.0, -45.0);
    let ty = terrain_height(target).max(0.0) + 1.0;
    Transform::from_xyz(p.x, y, p.y).looking_at(Vec3::new(target.x, ty, target.y), Vec3::Y)
}

pub fn woodland_floor() -> Transform {
    let p = Vec2::new(-56.1, 31.7);
    Transform::from_xyz(p.x, terrain_height(p) + 1.27, p.y).looking_at(
        Vec3::new(-58.0, terrain_height(Vec2::new(-59., 28.)) + 0.89, 27.5),
        Vec3::Y,
    )
}

pub fn grove_view() -> Transform {
    let p = Vec2::new(-54., 34.);
    Transform::from_xyz(p.x, terrain_height(p) + 1.7, p.y).looking_at(
        Vec3::new(-59., terrain_height(Vec2::new(-59., 28.)) + 3.5, 28.),
        Vec3::Y,
    )
}
pub fn lookdown_view() -> Transform {
    let p = Vec2::new(-54.0, 38.0);
    let y = terrain_height(p) + 1.75;
    let target = p + Vec2::new(2.2, -2.4);
    let ty = terrain_height(target) - 0.15;
    Transform::from_xyz(p.x, y, p.y).looking_at(Vec3::new(target.x, ty, target.y), Vec3::Y)
}

#[allow(clippy::too_many_arguments)]
pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut terrain_mats: ResMut<Assets<DownsTerrainMat>>,
    mut mountain_mats: ResMut<Assets<DownsMountainsMat>>,
    mut water_mats: ResMut<Assets<DownsWaterMat>>,
    mut sky_mats: ResMut<Assets<DownsSkyMat>>,
    wind_field: Res<wind::WindField>,
    local_field: Res<field::LocalField>,
    launch: Res<quality::LaunchConfig>,
    assets: Res<AssetServer>,
    mut cursor: Single<&mut CursorOptions>,
) {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let cli_night = std::env::args().any(|a| a == "--night");
    let cli_dawn = std::env::args().any(|a| a == "--dawn");
    let cli_dusk = std::env::args().any(|a| a == "--dusk");
    let cli_sunset = std::env::args().any(|a| a == "--sunset");
    let (initial_phase, time_locked) = if cli_night {
        (PHASE_NIGHT, true)
    } else if cli_dawn {
        (PHASE_DAWN, true)
    } else if cli_dusk {
        (PHASE_DUSK, true)
    } else if cli_sunset {
        (PHASE_SUNSET, true)
    } else {
        (PHASE_MORNING, smoke)
    };
    let initial_tod = eval_time_of_day(initial_phase);
    let initial_lighting = initial_tod.light_dir.extend(initial_tod.day);
    let initial_atmos = Vec4::new(initial_phase, initial_tod.twilight, initial_tod.dawn_glow, 0.0);
    let initial_moon = initial_tod.moon_dir.extend(initial_tod.moon_vis);
    let initial_weather_info = Vec4::new(0.0, 0.0, 0.0, initial_tod.twilight);
    let clouds = make_cloud_map(&mut images);
    // Day and sunset share a single linearly filterable RGB9E5 texture.
    let sky_radiance = images.add(Image::new(
        Extent3d {
            width: 2048,
            height: 1024,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        include_bytes!("../../assets/downs_sky.bin").to_vec(),
        TextureFormat::Rgb9e5Ufloat,
        RenderAssetUsages::RENDER_WORLD,
    ));
    let pebbles = load_repeating(&assets, "river_pebbles.png");
    let turf = load_repeating(&assets, "grass_ground.png");
    let soil = load_repeating(&assets, "forest_ground_04.png");
    let litter = load_repeating(&assets, "forest_leaves_03.png");

    let mut grading = ColorGrading::default();
    grading.global.post_saturation = 0.92;
    grading.midtones.contrast = 1.07;
    grading.highlights.gain = 1.00;

    let initial_cam = if deck_study::enabled() {
        deck_study::camera()
    } else if smoke && std::env::args().any(|a| a == "--ferry") {
        Transform::from_xyz(76.,terrain_height(Vec2::new(76.,339.))+1.75,339.).looking_at(Vec3::new(62.,9.,388.),Vec3::Y)
    } else if smoke && std::env::args().any(|a| a == "--north") {
        Transform::from_xyz(0., 160., -6180.).looking_at(Vec3::new(0.,0.,-5800.), Vec3::Y)
    } else if smoke && std::env::args().any(|a| a == "--signal") {
        rescue::preview()
    } else if smoke && std::env::args().any(|a| a == "--wade") {
        let start = if std::env::args().any(|a| a == "--stride") { 345.0 } else { 378.0 };
        Transform::from_xyz(-36.0, 1.8, start).looking_at(Vec3::new(-36.0, -0.7, start + 12.0), Vec3::Y)
    } else if std::env::args().any(|a| a == "--coast-aerial") {
        coast::coast_aerial_view()
    } else if std::env::args().any(|a| a == "--coast") {
        coast::coast_view()
    } else if std::env::args().any(|a| a == "--fauna") {
        fauna::view()
    } else if std::env::args().any(|a| a == "--floor") {
        woodland_floor()
    } else if std::env::args().any(|a| a == "--grove") {
        grove_view()
    } else if std::env::args().any(|a| a == "--river") {
        river_bank_view()
    } else if std::env::args().any(|a| a == "--wide") {
        wide_ridge_view()
    } else if std::env::args().any(|a| a == "--lookdown") {
        lookdown_view()
    } else {
        overlook_view()
    };

    let mut camera = commands.spawn((
        DownsCamera,
        Camera3d {
            depth_texture_usages: (bevy::render::render_resource::TextureUsages::RENDER_ATTACHMENT
                | bevy::render::render_resource::TextureUsages::TEXTURE_BINDING).into(),
            ..default()
        },
        player::beam::Pool::default(),
        bevy::render::view::Hdr,
        bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
        grading,
        bevy::post_process::bloom::Bloom {
            intensity: 0.042,
            ..bevy::post_process::bloom::Bloom::NATURAL
        },
        bevy::render::view::NoIndirectDrawing,
        Projection::Perspective(PerspectiveProjection {
            fov: 62.0f32.to_radians(),
            near: 0.15,
            far: 9800.0,
            ..default()
        }),
        initial_cam,
    ));
    launch.aa.apply(&mut camera);

    // Sky dome (1 draw call, large enough to enclose the 6.8 km mountain ring)
    commands.spawn((
        FollowSky,
        Name::new("Downs Sky"),
        Mesh3d(meshes.add(Sphere::new(8200.0).mesh().uv(40, 20))),
        MeshMaterial3d(sky_mats.add(DownsSkyMat {
            sky_radiance: sky_radiance.clone(),
            lighting: initial_lighting,
            sky_state: Vec4::new(0.0, 0.0, 0.48, 1.0),
            clouds: clouds.clone(),
            atmos: initial_atmos,
            moon: initial_moon,
        })),
        NotShadowCaster,
    ));

    // Distant sweeping highland mountain ranges (0.52-6.8 km, 1 draw call!)
    commands.spawn((
        Name::new("Highland Mountains"),
        Mesh3d(meshes.add(build_mountain_ring(256, 56))),
        MeshMaterial3d(mountain_mats.add(DownsMountainsMat {
            lighting: initial_lighting,
            sky_state: Vec4::new(0.0, 0.0, 0.48, 1.0),
            focus: Vec4::ZERO,
            clouds: clouds.clone(),
            weather_info: initial_weather_info,
        })),
        bevy::camera::visibility::NoFrustumCulling,
        NotShadowCaster,
    ));

    // Mega-scale rolling terrain (1 draw call, radial 152x152 grid out to 780 m)
    commands.spawn((
        Name::new("Mega Terrain"),
        Mesh3d(meshes.add(build_unit_grid(152))),
        MeshMaterial3d(terrain_mats.add(DownsTerrainMat {
            sky_radiance: sky_radiance.clone(),
            lighting: initial_lighting,
            sky_state: Vec4::new(0.0, 0.0, 0.48, 1.0),
            focus: Vec4::ZERO,
            clouds: clouds.clone(),
            pebbles: pebbles.clone(),
            turf,
            wind: wind_field.texture.clone(),
            soil,
            litter,
            clump: local_field.clump_tex.clone(),
            woods: default(),
            weather_info: initial_weather_info,
        })),
        bevy::camera::visibility::NoFrustumCulling,
        NotShadowCaster,
    ));

    // Wide refracting pebble river (1 zero-copy premultiplied draw call so submerged boulders, weeds & fish shine through)
    commands.spawn((
        Name::new("Wide River"),
        Mesh3d(meshes.add(build_unit_grid(88))),
        MeshMaterial3d(water_mats.add(DownsWaterMat {
            sky_radiance: sky_radiance.clone(),
            lighting: initial_lighting,
            sky_state: Vec4::new(0.0, 0.0, 0.48, 1.0),
            focus: Vec4::ZERO,
            clouds: clouds.clone(),
            pebbles,
            woods: default(),
            ripple_info: Vec4::ZERO,
            ripples: default(),
            boulders: [Vec4::ZERO; river_life::MAX_WATER_BOULDERS],
            weather_info: initial_weather_info,
        })),
        bevy::camera::visibility::NoFrustumCulling,
        NotShadowCaster,
    ));

    // 6-species GPU-instanced opaque meadow flora (6 draw calls total!)
    grass::spawn_rings(
        &mut commands,
        &mut meshes,
        wind_field.texture.clone(),
        clouds.clone(),
        local_field.terrain_tex.clone(),
        local_field.clump_tex.clone(),
        launch.quality,
    );

    // Quiet top-right status pill (padded container + crisp text child, hidden on --clean)
    commands
        .spawn((
            HudStatusPill,
            if launch.clean {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            },
            Node {
                position_type: PositionType::Absolute,
                top: px(14),
                right: px(14),
                padding: UiRect::axes(px(12), px(6)),
                ..default()
            },
            BorderRadius::all(px(6)),
            BackgroundColor(Color::srgba(0.03, 0.04, 0.05, 0.60)),
        ))
        .with_children(|parent| {
            parent.spawn((
                HudText,
                Text::new(""),
                TextFont {
                    font_size: 13.5,
                    ..default()
                },
                TextColor(Color::srgba(0.94, 0.93, 0.90, 0.92)),
            ));
        });

    if !smoke {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }

    commands.insert_resource(SceneState {
        _clouds: clouds,
        sky_radiance,
        drift: Vec2::ZERO,
        day_phase: initial_phase,
        time_locked,
        golden_hour: initial_tod.golden_hour,
        trail: [Vec4::ZERO; 4],
        trail_idx: 0,
        last_step: initial_cam.translation.xz(),
        smoke,
        traverse: smoke && std::env::args().any(|a| a == "--traverse"),
        frame_times: Vec::new(),
        fps_frames: 0,
        fps_last: 0.0,
        fps: 0.0,
        samples: 0,
        hud_expanded: false,
    });
}

#[allow(clippy::too_many_arguments)]
pub fn control(
    (time, real_time): (Res<Time>, Res<Time<Real>>),
    (keys, mouse): (Res<ButtonInput<KeyCode>>, Res<AccumulatedMouseMotion>),
    mut view: ResMut<player::View>,
    mut state: ResMut<SceneState>,
    menu: Res<menu::MenuState>,
    (woods, weather, quality, tour): (
        Res<woods::Woods>,
        Res<weather::WeatherState>,
        Res<quality::QualityState>,
        Res<quality::ScenicTour>,
    ),
    mut wind_field: ResMut<wind::WindField>,
    mut cam: Single<&mut Transform, With<DownsCamera>>,
    mut sky_follow: Query<&mut Transform, (With<FollowSky>, Without<DownsCamera>)>,
    mut hud: Single<&mut Text, With<HudText>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut win: Single<&mut Window>,
) {
    let paused = menu.is_open();
    let dt = if paused {
        0.0
    } else {
        time.delta_secs().min(0.05)
    };

    if !paused {
        view.begin(&keys, &mut cam, tour.active);
        if keys.just_pressed(KeyCode::F2) {
            win.present_mode = if win.present_mode == bevy::window::PresentMode::AutoNoVsync {
                bevy::window::PresentMode::AutoVsync
            } else {
                bevy::window::PresentMode::AutoNoVsync
            };
        }
        if keys.just_pressed(KeyCode::KeyG) {
            wind_field.cycle_manual();
        }
        if keys.just_pressed(KeyCode::KeyT) {
            state.skip_time_phase();
        }
        state.advance_time(dt);
        if keys.just_pressed(KeyCode::F1) {
            state.hud_expanded = !state.hud_expanded;
        }
        if keys.just_pressed(KeyCode::Digit6) {
            **cam = coast::coast_view();
        } else if keys.just_pressed(KeyCode::Digit5) {
            **cam = woodland_floor();
        } else if keys.just_pressed(KeyCode::Digit4) {
            **cam = grove_view();
        } else if keys.just_pressed(KeyCode::Digit1) {
            **cam = overlook_view();
        } else if keys.just_pressed(KeyCode::Digit2) {
            **cam = river_bank_view();
        } else if keys.just_pressed(KeyCode::Digit3) {
            **cam = wide_ridge_view();
        }
    }

    if !paused && !state.smoke && !tour.active && win.focused {
        let (yaw, pitch, _) = cam.rotation.to_euler(EulerRot::YXZ);
        let delta = mouse.delta * menu.mouse_sensitivity();
        let yaw = yaw - delta.x;
        let pitch = (pitch - delta.y).clamp(-1.45, 1.45);
        cam.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);

        let down = |k| keys.pressed(k) as u8 as f32;
        let input = Vec3::new(
            down(KeyCode::KeyD) - down(KeyCode::KeyA),
            0.0,
            down(KeyCode::KeyS) - down(KeyCode::KeyW),
        )
        .normalize_or_zero();
        let speed = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
            16.0
        } else {
            5.8
        };
        let motion = view.motion(Quat::from_rotation_y(yaw) * input, speed, dt);
        let next = woods.walk(cam.translation.xz(), motion.xz() * dt);
        cam.translation.x = next.x;
        cam.translation.z = next.y;
        let ground = terrain_height(cam.translation.xz()).max(-0.55);
        cam.translation.y = ground + 1.75;
    }

    if state.traverse {
        // Cross the local terrain cache and the woodland streaming boundaries.
        let t = (real_time.elapsed_secs() - 2.).clamp(0., 10.);
        let p = Vec2::new(-58. + 2.7 * t, 42. - 11. * t);
        **cam = Transform::from_xyz(p.x, terrain_height(p).max(0.) + 1.75, p.y)
            .looking_to(Vec3::new(0.45, -0.11, -1.), Vec3::Y);
        if t > 0. {
            state.frame_times.push(real_time.delta_secs() * 1000.);
        }
        if t >= 10. {
            state.frame_times.sort_unstable_by(f32::total_cmp);
            let times = &state.frame_times;
            let n = times.len();
            println!(
                "traverse frames={n} median={:.2}ms p95={:.2}ms max={:.2}ms",
                times[n / 2],
                times[n * 95 / 100],
                times[n - 1]
            );
            exit.write(AppExit::Success);
        }
    }
    for slot in &mut state.trail {
        slot.z = (slot.z - dt * 0.55).max(0.0);
    }
    let pos_xz = cam.translation.xz();
    if !view.third && pos_xz.distance_squared(state.last_step) > 0.65 * 0.65 {
        state.last_step = pos_xz;
        let idx = state.trail_idx;
        state.trail[idx] = Vec4::new(pos_xz.x, pos_xz.y, 1.0, 0.0);
        state.trail_idx = (idx + 1) % 4;
    }

    view.follow(&mut cam, &woods, dt, tour.active);
    for mut t in &mut sky_follow {
        t.translation.x = cam.translation.x;
        t.translation.z = cam.translation.z;
    }

    state.drift = (state.drift + wind_field.main_dir * dt * 0.006).rem_euclid(Vec2::ONE);

    state.fps_frames += 1;
    let now = real_time.elapsed_secs_f64();
    let span = now - state.fps_last;
    if state.fps_frames >= 2 && span >= 1.0 {
        state.fps = state.fps_frames as f64 / span;
        state.fps_frames = 0;
        state.fps_last = now;
        state.samples += 1;

        let tod = state.time_of_day();
        hud.0 = quality::format_hud_pill(
            state.fps,
            state.hud_expanded,
            quality.preset,
            tour.active,
            &wind_field,
            &weather,
            &win,
            cam.translation,
        );

        if state.smoke {
            let (rw, rh, _) = quality::scaled_render_dims(
                quality.preset,
                win.physical_width(),
                win.physical_height(),
            );
            println!(
                "sample={} fps={:.1} ms={:.1} res={}x{} render={}x{} quality={} tod={} wind={} weather={}",
                state.samples,
                state.fps,
                1000.0 / state.fps.max(1.0),
                win.physical_width(),
                win.physical_height(),
                rw,
                rh,
                quality.preset.label(),
                tod.phase_name,
                wind_field.preset_name(),
                weather.label()
            );
            let out_name = std::env::args()
                .skip_while(|a| a != "--out")
                .nth(1)
                .unwrap_or_else(|| "downs-capture.png".to_string());
            if !state.traverse && state.samples == 5 {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(out_name));
            }
            if !state.traverse && state.samples >= 7 {
                exit.write(AppExit::Success);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn sync_materials(
    view: Res<player::View>,
    state: Res<SceneState>,
    wind_field: Res<wind::WindField>,
    local_field: Res<field::LocalField>,
    weather: Res<weather::WeatherState>,
    mut cam: Single<(&Transform, &mut ColorGrading), With<DownsCamera>>,
    mut terrain_mats: ResMut<Assets<DownsTerrainMat>>,
    mut mountain_mats: ResMut<Assets<DownsMountainsMat>>,
    mut water_mats: ResMut<Assets<DownsWaterMat>>,
    mut sky_mats: ResMut<Assets<DownsSkyMat>>,
    mut grass_rings: Query<&mut grass::GrassRing>,
    mut canopy: ResMut<Assets<woods::Canopy>>,
) {
    let tod = state.time_of_day();
    let day = (tod.day * weather.day_factor()).clamp(0.0, 1.0);
    let lighting = tod.light_dir.extend(day);

    let base_cover = 0.47 + 0.06 * (wind_field.time * 0.025).sin();
    let cover = weather.cloud_cover(base_cover);
    let wind_strength = wind_field.strength * weather.wind_boost();
    let sky_state = Vec4::new(state.drift.x, state.drift.y, cover, wind_strength);
    let weather_info = weather.weather_uniform(tod.twilight);
    let sky_atmos = Vec4::new(state.day_phase, tod.twilight, tod.dawn_glow, weather.wetness);
    let sky_moon = tod.moon_dir.extend(tod.moon_vis);

    let (cam_tf, ref mut grading) = *cam;
    let night_amt = (1.0 - tod.day).clamp(0.0, 1.0);
    grading.global.exposure = weather.exposure_offset() - 0.16 * night_amt;
    grading.global.post_saturation = weather.post_saturation() - 0.08 * night_amt;
    grading.midtones.contrast = weather.midtones_contrast() + 0.04 * night_amt;

    let pos_xz = cam_tf.translation.xz();
    let snapped = (pos_xz / 2.0).floor() * 2.0;
    let focus_terrain = Vec4::new(snapped.x, wind_field.time, snapped.y, weather.wetness);
    let focus_wind = Vec4::new(
        wind_field.center.x,
        wind_field.time,
        wind_field.center.y,
        1.0,
    );
    let field_focus = Vec4::new(
        local_field.center.x,
        field::TERRAIN_SPAN,
        local_field.center.y,
        wind::WIND_SPAN,
    );

    for (_, m) in canopy.iter_mut() {
        m.sun = lighting;
        m.sky = sky_state;
    }
    for (_, m) in terrain_mats.iter_mut() {
        m.lighting = lighting;
        m.sky_state = sky_state;
        m.focus = focus_terrain;
        m.weather_info = weather_info;
    }
    for (_, m) in mountain_mats.iter_mut() {
        m.lighting = lighting;
        m.sky_state = sky_state;
        m.focus = focus_terrain;
        m.weather_info = weather_info;
    }
    for (_, m) in water_mats.iter_mut() {
        m.lighting = lighting;
        m.sky_state = sky_state;
        m.focus = focus_terrain;
        m.weather_info = weather_info;
    }
    for (_, m) in sky_mats.iter_mut() {
        m.lighting = lighting;
        m.sky_state = sky_state;
        m.atmos = sky_atmos;
        m.moon = sky_moon;
    }
    let contact = view.contact(pos_xz);
    for mut ring in &mut grass_rings {
        ring.uniforms.lighting = lighting;
        ring.uniforms.sky_state = sky_state;
        ring.uniforms.focus = focus_wind;
        ring.uniforms.field_focus = field_focus;
        ring.uniforms.contact = contact;
        ring.uniforms.trail = state.trail;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_scene_state(day_phase: f32, smoke: bool, time_locked: bool) -> SceneState {
        let tod = eval_time_of_day(day_phase);
        SceneState {
            _clouds: Handle::default(),
            sky_radiance: Handle::default(),
            drift: Vec2::ZERO,
            day_phase,
            time_locked,
            golden_hour: tod.golden_hour,
            trail: [Vec4::ZERO; 4],
            trail_idx: 0,
            last_step: Vec2::ZERO,
            smoke,
            traverse: false,
            frame_times: Vec::new(),
            fps_frames: 0,
            fps_last: 0.0,
            fps: 0.0,
            samples: 0,
            hud_expanded: false,
        }
    }

    #[test]
    fn time_of_day_preserves_day_and_sunset_baselines() {
        let morning = eval_time_of_day(PHASE_MORNING);
        let expected_day = Vec3::new(0.68, 0.57, -0.55).normalize();
        assert!((morning.light_dir - expected_day).length() < 1e-5);
        assert!((morning.day - 1.0).abs() < 1e-6);
        assert_eq!(morning.twilight, 0.0);
        assert_eq!(morning.dawn_glow, 0.0);
        assert_eq!(morning.moon_vis, 0.0);
        assert!(!morning.golden_hour);
        assert_eq!(morning.phase_name, "Morning");

        let sunset = eval_time_of_day(PHASE_SUNSET);
        let expected_sunset = Vec3::new(0.64, 0.165, -0.75).normalize();
        assert!((sunset.light_dir - expected_sunset).length() < 1e-5);
        assert!((sunset.day - 1.0).abs() < 1e-6);
        assert_eq!(sunset.twilight, 0.0);
        assert_eq!(sunset.moon_vis, 0.0);
        assert!(sunset.golden_hour);
        assert_eq!(sunset.phase_name, "Sunset");
    }

    #[test]
    fn time_of_day_night_moon_arc_is_legible_and_continuous() {
        let night = eval_time_of_day(PHASE_NIGHT);
        assert!(night.day <= 0.01);
        assert!(night.moon_vis > 0.95);
        assert!(
            night.light_dir.y > 0.22,
            "moonlight elevation should stay well above horizon for legible slopes, got {}",
            night.light_dir.y
        );
        assert!((night.light_dir - night.moon_dir).length() < 1e-4);
        assert_eq!(night.phase_name, "Night");

        let dusk = eval_time_of_day(PHASE_DUSK);
        assert!(dusk.twilight > 0.9);
        assert!(dusk.day > 0.15 && dusk.day < 0.50);
        assert_eq!(dusk.phase_name, "Twilight");

        let dawn = eval_time_of_day(PHASE_DAWN);
        assert!(dawn.dawn_glow > 0.9);
        assert!(dawn.day > 0.5 && dawn.day < 0.9);
        assert_eq!(dawn.phase_name, "Dawn");

        // Verify continuous periodic loop with no sudden discontinuities across 240 steps
        let mut prev = eval_time_of_day(0.0);
        for i in 1..=240 {
            let p = i as f32 / 240.0;
            let cur = eval_time_of_day(p);
            assert!(cur.light_dir.is_normalized());
            assert!(cur.light_dir.y > 0.01);
            assert!((cur.day - prev.day).abs() < 0.15);
            assert!((cur.light_dir - prev.light_dir).length() < 0.15);
            prev = cur;
        }
        let wrapped = eval_time_of_day(1.0);
        assert!((wrapped.light_dir - eval_time_of_day(0.0).light_dir).length() < 1e-5);
        assert!((wrapped.day - eval_time_of_day(0.0).day).abs() < 1e-5);
    }

    #[test]
    fn time_phase_skip_and_smoke_determinism() {
        let mut s = test_scene_state(PHASE_MORNING, false, false);
        s.advance_time(12.0);
        assert!((s.day_phase - 12.0 / DAY_CYCLE_SECS).abs() < 1e-5);

        // [T] instant skips Morning -> Sunset -> Dusk -> Night -> Morning
        let mut p = PHASE_MORNING;
        p = next_time_phase(p);
        assert!((p - PHASE_SUNSET).abs() < 1e-6);
        p = next_time_phase(p);
        assert!((p - PHASE_DUSK).abs() < 1e-6);
        p = next_time_phase(p);
        assert!((p - PHASE_NIGHT).abs() < 1e-6);
        p = next_time_phase(p);
        assert!((p - PHASE_MORNING).abs() < 1e-6);

        // Smoke mode locks time deterministically
        let mut smoke_day = test_scene_state(PHASE_MORNING, true, true);
        let mut smoke_night = test_scene_state(PHASE_NIGHT, true, true);
        for _ in 0..200 {
            smoke_day.advance_time(0.05);
            smoke_night.advance_time(0.05);
        }
        assert_eq!(smoke_day.day_phase, PHASE_MORNING);
        assert_eq!(smoke_night.day_phase, PHASE_NIGHT);
    }

    #[test]
    fn terrain_and_mountain_heights_are_unified_finite_and_continuous_past_2000m() {
        // Inside 560 m valley (z <= 280 m), terrain_height == downs_base_height identically.
        for &(x, z) in &[
            (0.0, 0.0),
            (-58.0, 42.0),
            (-94.0, 68.0),
            (240.0, -310.0),
            (-380.0, 260.0),
        ] {
            let p = Vec2::new(x, z);
            assert!(p.length() <= 560.0);
            assert_eq!(mountain_relief(p), 0.0);
            assert_eq!(terrain_height(p), downs_base_height(p));
            assert_eq!(terrain_height(p), mountain_height(p));
        }

        // Sweep radially out to 2500 m along 8 compass directions: finite, bounded, continuous (no seam jumps).
        for k in 0..8 {
            let ang = (k as f32) * std::f32::consts::FRAC_PI_4;
            let dir = Vec2::new(ang.cos(), ang.sin());
            let mut prev_h = terrain_height(Vec2::ZERO);
            for step in 1..=250 {
                let r = step as f32 * 10.0; // 10 m .. 2500 m
                let p = dir * r;
                let h = terrain_height(p);
                let mh = mountain_height(p);
                assert!(h.is_finite(), "non-finite terrain height at {p:?}");
                if p.y <= 280.0 {
                    assert_eq!(h, mh, "inland terrain_height and mountain_height must stay unified");
                }
                assert!(
                    (-14.0..=1400.0).contains(&h),
                    "unexpected height {h} at {p:?}"
                );
                let jump = (h - prev_h).abs();
                assert!(
                    jump < 22.0,
                    "discontinuity jump {jump:.2}m over 10m step at r={r}m dir={dir:?}"
                );
                prev_h = h;
            }
        }

        // Confirm highlands actually rise noticeably around the 2500 m ring.
        let ring_peak_max = (0..36)
            .map(|i| {
                let a = (i as f32 / 36.0) * std::f32::consts::TAU;
                terrain_height(Vec2::new(a.cos(), a.sin()) * 2500.0)
            })
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            ring_peak_max > 60.0,
            "expected substantial highland mountains at 2500 m ring, got max {ring_peak_max:.1}m"
        );
    }

    #[test]
    fn outer_island_edges_fade_to_seabed_and_stay_continuous() {
        for p in [
            Vec2::new(-6200.0, 0.0),
            Vec2::new(6200.0, 0.0),
            Vec2::new(0.0, -6200.0),
        ] {
            assert!((terrain_height(p) + 12.0).abs() < 1e-4, "edge at {p:?}");
            assert_eq!(terrain_height(p), mountain_height(p));
        }

        for (axis, sign) in [(Vec2::X, -1.0), (Vec2::X, 1.0), (Vec2::Y, -1.0)] {
            let mut prev = terrain_height(axis * (sign * 5400.0));
            for step in 1..=80 {
                let distance = 5400.0 + step as f32 * 10.0;
                let p = axis * (sign * distance);
                let h = terrain_height(p);
                assert!(h.is_finite());
                assert!((h - prev).abs() < 50.0, "outer edge jump at {p:?}: {prev} -> {h}");
                prev = h;
            }
        }

        // The authored southern estuary remains the island's south coast.
        let mouth = Vec2::new(river_center(385.0), 385.0);
        assert!(terrain_height(mouth) < 0.0);
        assert!(terrain_height(Vec2::new(15.0, 338.0)) < 0.0);
        assert!(terrain_height(Vec2::new(110.0, 338.0)) > 0.0);
    }
}
