//! Dynamic Weather & Rain system for Rolling Downs:
//! - Smooth transitions between Clear, Overcast, and Rain (`[R]` cycles, `--rain` / `--overcast` CLI flags)
//! - GPU-wrapped falling slanted rain streaks (1 draw call, zero fragment work when clear)
//! - Low-lying drifting valley mist sheets & river-hollow wisps (1 draw call, zero work when clear)

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use super::{SceneState, river_center, river_half_width, wind::WindField};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherPreset {
    Clear,
    Overcast,
    Rain,
}

impl WeatherPreset {
    pub fn next(self) -> Self {
        match self {
            Self::Clear => Self::Overcast,
            Self::Overcast => Self::Rain,
            Self::Rain => Self::Clear,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Overcast => "Overcast",
            Self::Rain => "Rain",
        }
    }

    /// Target `(rain_intensity, overcast, wetness)` for each preset.
    pub fn targets(self) -> (f32, f32, f32) {
        match self {
            Self::Clear => (0.0, 0.0, 0.0),
            Self::Overcast => (0.0, 0.78, 0.22),
            Self::Rain => (1.0, 1.0, 1.0),
        }
    }
}

/// Live dynamic weather state shared with `sync_materials`, rain/mist rendering, and wildlife.
#[derive(Resource, Clone, Debug)]
pub struct WeatherState {
    pub preset: WeatherPreset,
    pub rain_intensity: f32,
    pub overcast: f32,
    pub wetness: f32,
}

impl WeatherState {
    pub fn from_preset(preset: WeatherPreset) -> Self {
        let (rain_intensity, overcast, wetness) = preset.targets();
        Self {
            preset,
            rain_intensity,
            overcast,
            wetness,
        }
    }

    pub fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let preset = if args.iter().any(|a| a == "--rain") {
            WeatherPreset::Rain
        } else if args.iter().any(|a| a == "--overcast") {
            WeatherPreset::Overcast
        } else {
            WeatherPreset::Clear
        };
        Self::from_preset(preset)
    }

    pub fn cycle(&mut self) {
        self.preset = self.preset.next();
    }

    pub fn label(&self) -> &'static str {
        self.preset.name()
    }

    /// Smoothly advance weather scalars toward the active preset's targets.
    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        let (target_rain, target_overcast, target_wet) = self.preset.targets();

        let rain_rate = 1.0 - (-dt * 1.45).exp();
        let cloud_rate = 1.0 - (-dt * 0.95).exp();
        // Ground gets wet slightly faster than it dries out.
        let wet_speed = if target_wet > self.wetness { 0.85 } else { 0.35 };
        let wet_rate = 1.0 - (-dt * wet_speed).exp();

        self.rain_intensity = (self.rain_intensity + (target_rain - self.rain_intensity) * rain_rate)
            .clamp(0.0, 1.0);
        self.overcast =
            (self.overcast + (target_overcast - self.overcast) * cloud_rate).clamp(0.0, 1.0);
        self.wetness = (self.wetness + (target_wet - self.wetness) * wet_rate).clamp(0.0, 1.0);
    }

    /// Drives `sky_state.z` cloud cover smoothly without altering Clear baseline (`overcast == 0`).
    pub fn cloud_cover(&self, base_cover: f32) -> f32 {
        let target = 0.86 + 0.18 * self.rain_intensity;
        base_cover + (target - base_cover) * self.overcast
    }

    /// Wind strength multiplier for rain/overcast gusts (`1.0` in Clear).
    pub fn wind_boost(&self) -> f32 {
        1.0 + 0.16 * self.overcast + 0.32 * self.rain_intensity
    }

    /// Valley mist & rain-haze density (`0.0` in Clear).
    pub fn mist_density(&self) -> f32 {
        (self.overcast * 0.44 + self.rain_intensity * 0.56).clamp(0.0, 1.0)
    }

    /// Subtle daylight intensity factor (`1.0` in Clear so existing day/sunset lighting is untouched).
    pub fn day_factor(&self) -> f32 {
        1.0 - 0.06 * self.overcast - 0.06 * self.rain_intensity
    }

    /// Subtle exposure adjustment (`0.0` in Clear).
    pub fn exposure_offset(&self) -> f32 {
        -0.11 * self.overcast - 0.10 * self.rain_intensity
    }

    /// Post-saturation target (`0.92` in Clear, matching baseline ColorGrading).
    pub fn post_saturation(&self) -> f32 {
        0.92 - 0.13 * self.overcast - 0.07 * self.rain_intensity
    }

    /// Midtone contrast target (`1.07` in Clear, matching baseline ColorGrading).
    pub fn midtones_contrast(&self) -> f32 {
        1.07 - 0.05 * self.overcast
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct WeatherMat {
    #[uniform(0)]
    pub lighting: Vec4,
    #[uniform(1)]
    pub sky_state: Vec4,
    #[uniform(2)]
    pub weather: Vec4,
    #[uniform(3)]
    pub wind_time: Vec4,
    #[texture(4)]
    #[sampler(5)]
    pub clouds: Handle<Image>,
}

impl Material for WeatherMat {
    fn vertex_shader() -> ShaderRef {
        "downs_rain.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "downs_rain.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        desc: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        desc.primitive.cull_mode = None;
        if let Some(ds) = desc.depth_stencil.as_mut() {
            ds.depth_write_enabled = false;
        }
        Ok(())
    }
}

#[derive(Component)]
struct RainVolume;

#[derive(Component)]
struct ValleyMist;

pub struct WeatherPlugin;

impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(WeatherState::from_args())
            .add_plugins(MaterialPlugin::<WeatherMat> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            })
            .add_systems(Startup, setup_weather.after(super::setup))
            .add_systems(Update, update_weather.before(super::sync_materials));
    }
}

struct Rng(u32);
impl Rng {
    fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

/// Single batched mesh of `near_count + far_count` camera-wrapped falling raindrop streaks.
fn build_rain_mesh(near_count: usize, far_count: usize) -> Mesh {
    let total = near_count + far_count;
    let mut pos = Vec::with_capacity(total * 4);
    let mut norm = Vec::with_capacity(total * 4);
    let mut uv = Vec::with_capacity(total * 4);
    let mut col = Vec::with_capacity(total * 4);
    let mut idx = Vec::with_capacity(total * 6);

    let mut rng = Rng(0x5A17_9311);
    for i in 0..total {
        let sx = rng.next_f32();
        let sy = rng.next_f32();
        let sz = rng.next_f32();
        let speed_seed = rng.next_f32();
        let len_seed = rng.next_f32();
        let alpha_seed = rng.next_f32();
        let layer_id = if i < near_count { 0.0 } else { 1.0 };

        let base = (i * 4) as u32;
        for &(u, v) in &[(-1.0f32, 0.0f32), (1.0, 0.0), (1.0, 1.0), (-1.0, 1.0)] {
            pos.push([sx, sy, sz]);
            norm.push([0.0, 1.0, 0.0]);
            uv.push([u, v]);
            col.push([speed_seed, len_seed, alpha_seed, layer_id]);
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

/// Single batched mesh of 22 soft drifting volumetric valley mist wisps hugging `river_center(z)`.
/// Avoids flat horizontal ribbon overdraw while giving layered, seamless valley mist from every angle.
fn build_valley_mist_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    let mut rng = Rng(0x2F84_B107);
    for i in 0..22 {
        let frac = (i as f32 + 0.5) / 22.0;
        let z = -235.0 + frac * 310.0 + (rng.next_f32() - 0.5) * 14.0;
        let rc = river_center(z);
        let rw = river_half_width(z);
        let x = rc + (rng.next_f32() - 0.5) * (rw * 3.8 + 44.0);
        let y = 4.6 + rng.next_f32() * 13.5;
        let hw = 30.0 + rng.next_f32() * 34.0;
        let hh = 9.5 + rng.next_f32() * 9.5;
        let phase = rng.next_f32() * std::f32::consts::TAU;
        let drift_spd = 0.65 + rng.next_f32() * 0.75;
        let base_op = 0.28 + rng.next_f32() * 0.14;

        let base_v = pos.len() as u32;
        for &(u, v) in &[(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pos.push([x, y, z]);
            norm.push([hw, hh, 0.0]);
            uv.push([u, v]);
            col.push([phase, drift_spd, base_op, 1.0]);
        }
        idx.extend([base_v, base_v + 1, base_v + 2, base_v, base_v + 2, base_v + 3]);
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

fn setup_weather(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<WeatherMat>>,
    state: Res<SceneState>,
    weather: Res<WeatherState>,
) {
    let base_lighting = Vec4::new(0.68, 0.57, -0.55, weather.day_factor());
    let base_sky = Vec4::new(0.0, 0.0, weather.cloud_cover(0.47), 1.0);

    let rain_mat = mats.add(WeatherMat {
        lighting: base_lighting,
        sky_state: base_sky,
        weather: Vec4::new(weather.rain_intensity, weather.overcast, weather.wetness, 0.0),
        wind_time: Vec4::new(0.84, 0.54, 0.0, weather.mist_density()),
        clouds: state._clouds.clone(),
    });
    commands.spawn((
        RainVolume,
        Name::new("Rain Streaks"),
        Mesh3d(meshes.add(build_rain_mesh(1750, 750))),
        MeshMaterial3d(rain_mat),
        NoFrustumCulling,
        NotShadowCaster,
    ));

    let mist_mat = mats.add(WeatherMat {
        lighting: base_lighting,
        sky_state: base_sky,
        weather: Vec4::new(weather.rain_intensity, weather.overcast, weather.wetness, 1.0),
        wind_time: Vec4::new(0.84, 0.54, 0.0, weather.mist_density()),
        clouds: state._clouds.clone(),
    });
    commands.spawn((
        ValleyMist,
        Name::new("Valley Mist"),
        Mesh3d(meshes.add(build_valley_mist_mesh())),
        MeshMaterial3d(mist_mat),
        NoFrustumCulling,
        NotShadowCaster,
    ));
}

fn update_weather(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<SceneState>,
    wind_field: Res<WindField>,
    mut weather: ResMut<WeatherState>,
    mut mats: ResMut<Assets<WeatherMat>>,
) {
    if keys.just_pressed(KeyCode::KeyR) {
        weather.cycle();
    }
    let dt = time.delta_secs().min(0.05);
    weather.step(dt);

    let sun_dir = if state.golden_hour {
        Vec3::new(0.64, 0.165, -0.75).normalize()
    } else {
        Vec3::new(0.68, 0.57, -0.55).normalize()
    };
    let lighting = sun_dir.extend(weather.day_factor());
    let base_cover = 0.47 + 0.06 * (wind_field.time * 0.025).sin();
    let sky_state = Vec4::new(
        state.drift.x,
        state.drift.y,
        weather.cloud_cover(base_cover),
        wind_field.strength * weather.wind_boost(),
    );
    let wind_time = Vec4::new(
        wind_field.main_dir.x,
        wind_field.main_dir.y,
        wind_field.time,
        weather.mist_density(),
    );

    for (_, m) in mats.iter_mut() {
        let mode = m.weather.w;
        m.lighting = lighting;
        m.sky_state = sky_state;
        m.weather = Vec4::new(weather.rain_intensity, weather.overcast, weather.wetness, mode);
        m.wind_time = wind_time;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_preset_cycles_cleanly() {
        let mut w = WeatherState::from_preset(WeatherPreset::Clear);
        assert_eq!(w.preset, WeatherPreset::Clear);
        assert_eq!(w.label(), "Clear");

        w.cycle();
        assert_eq!(w.preset, WeatherPreset::Overcast);
        assert_eq!(w.label(), "Overcast");

        w.cycle();
        assert_eq!(w.preset, WeatherPreset::Rain);
        assert_eq!(w.label(), "Rain");

        w.cycle();
        assert_eq!(w.preset, WeatherPreset::Clear);
    }

    #[test]
    fn weather_lerps_smoothly_toward_targets() {
        let mut w = WeatherState::from_preset(WeatherPreset::Clear);
        assert_eq!(w.rain_intensity, 0.0);
        assert_eq!(w.overcast, 0.0);
        assert_eq!(w.wetness, 0.0);
        // Clear baseline leaves cloud_cover, wind_boost, and day_factor untouched.
        assert!((w.cloud_cover(0.47) - 0.47).abs() < 1e-6);
        assert!((w.wind_boost() - 1.0).abs() < 1e-6);
        assert!((w.day_factor() - 1.0).abs() < 1e-6);
        assert_eq!(w.mist_density(), 0.0);

        w.cycle(); // Overcast
        for _ in 0..20 {
            w.step(0.05);
        }
        assert!(w.overcast > 0.4 && w.overcast < 0.78);
        assert_eq!(w.rain_intensity, 0.0);
        assert!(w.mist_density() > 0.15);

        w.cycle(); // Rain
        for _ in 0..160 {
            w.step(0.05);
        }
        assert!(w.rain_intensity > 0.99);
        assert!(w.overcast > 0.99);
        assert!(w.wetness > 0.95);
        assert!(w.cloud_cover(0.47) > 0.95);
        assert!(w.wind_boost() > 1.4);

        // Drying back to Clear is smooth and monotonic
        w.cycle(); // Clear
        let prev_rain = w.rain_intensity;
        let prev_wet = w.wetness;
        w.step(0.05);
        assert!(w.rain_intensity < prev_rain);
        assert!(w.wetness < prev_wet);
        for _ in 0..300 {
            w.step(0.05);
        }
        assert!(w.rain_intensity < 0.01);
        assert!(w.overcast < 0.01);
        assert!(w.wetness < 0.02);
    }
}
