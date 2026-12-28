//! Real-time 2D spatial wind field simulation covering a 256 m x 256 m arena around the player.
//! Combines traveling damped-spring gust fronts (gokayfem/glsl-studies harmonics),
//! intersecting cross-wind bands, and terrain-deflected curl eddies into an Rgba16Float texture
//! sampled once per grass blade in downs_grass.wgsl and per pixel on distant hills/puddles.
//! Broad gust fronts are evaluated once per wind texel, adapted from
//! corporateshark/lightweightvk_ai under MIT; see `docs/third-party/lightweightvk_ai-grass-attribution.md`.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use super::{f32_to_f16_bits, terrain_height};

pub const WIND_GRID: usize = 96;
pub const WIND_SPAN: f32 = 256.0;
pub const MANUAL_WIND_COOLDOWN_SECS: f32 = 45.0;

#[derive(Resource)]
pub struct WindField {
    pub texture: Handle<Image>,
    pub center: Vec2,
    pub cached_center: Vec2,
    pub terrain_cache: Vec<[f32; 3]>, // (ridge_boost, grad_x, grad_z) per texel — cached on camera step!
    pub time: f32,
    pub preset: usize, // 0 = Breezy, 1 = Gale / Storm gusts, 2 = Gentle
    pub main_dir: Vec2,
    pub strength: f32,
    pub manual_cooldown: f32,
    pub auto_activity: f32,
}

impl WindField {
    pub fn cycle_manual(&mut self) {
        self.preset = (self.preset + 1) % 3;
        self.manual_cooldown = MANUAL_WIND_COOLDOWN_SECS;
    }

    pub fn set_auto(&mut self) {
        self.manual_cooldown = 0.0;
    }

    pub fn set_fixed_preset(&mut self, preset: usize) {
        self.preset = preset % 3;
        self.manual_cooldown = 1.0e9;
    }

    pub fn preset_name(&self) -> &'static str {
        if self.manual_cooldown > 0.0 || self.auto_activity < 0.0 {
            match self.preset {
                1 => "Strong valley gusts",
                2 => "Gentle drift",
                _ => "Breezy swells",
            }
        } else if self.auto_activity > 0.68 {
            "Storm gusts"
        } else if self.auto_activity < 0.28 {
            "Gentle drift"
        } else {
            "Breezy swells"
        }
    }
}

/// Tuned wind envelope for a weather activity level or manual preset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindProfile {
    pub base_gain: f32,
    pub gust_gain: f32,
    pub eddy_gain: f32,
    pub speed_mul: f32,
}

impl WindProfile {
    /// Combined scalar wind intensity published in `WindField::strength` and `sky_state.w`.
    pub fn strength(self) -> f32 {
        self.base_gain + 0.55 * self.gust_gain
    }
}

/// Maps normalized weather activity `[0, 1]` to a calm-by-default meadow breeze that surges
/// nonlinearly into dramatic gusts when overcast/rain storms roll in.
pub fn wind_profile_for_activity(activity: f32) -> WindProfile {
    let a = activity.clamp(0.0, 1.0);
    let storm = a * a;
    WindProfile {
        base_gain: 0.14 + 0.28 * a + 0.44 * storm,
        gust_gain: 0.24 + 0.40 * a + 0.80 * storm,
        eddy_gain: 0.12 + 0.18 * a + 0.30 * storm,
        speed_mul: 0.50 + 0.36 * a + 0.58 * storm,
    }
}

/// Manual/smoke presets: `0` = calm breezy swells (default), `1` = dramatic storm gusts, `2` = gentle drift.
pub fn wind_profile_for_preset(preset: usize) -> WindProfile {
    match preset % 3 {
        1 => WindProfile {
            base_gain: 0.80,
            gust_gain: 1.36,
            eddy_gain: 0.56,
            speed_mul: 1.40,
        },
        2 => WindProfile {
            base_gain: 0.14,
            gust_gain: 0.26,
            eddy_gain: 0.12,
            speed_mul: 0.48,
        },
        _ => WindProfile {
            base_gain: 0.24,
            gust_gain: 0.46,
            eddy_gain: 0.20,
            speed_mul: 0.68,
        },
    }
}

/// Organic wind modulation blending slow meadow breath with incoming overcast/rain fronts.
pub fn compute_organic_wind_activity(t: f32, overcast: f32, rain_intensity: f32) -> f32 {
    let breath = 0.5 + 0.5 * (t * 0.042).sin() * (0.65 + 0.35 * (t * 0.023 + 0.7).cos());
    let calm_swell = 0.10 + 0.26 * breath;
    let storm_drive = 0.34 * overcast + 0.48 * rain_intensity;
    (calm_swell + storm_drive).clamp(0.0, 1.0)
}

pub fn init(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let pixels = vec![0u8; WIND_GRID * WIND_GRID * 8];
    let mut img = Image::new(
        Extent3d {
            width: WIND_GRID as u32,
            height: WIND_GRID as u32,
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
    let handle = images.add(img);
    commands.insert_resource(WindField {
        texture: handle,
        center: Vec2::ZERO,
        cached_center: Vec2::splat(99999.0),
        terrain_cache: vec![[1.0, 0.0, 0.0]; WIND_GRID * WIND_GRID],
        time: 0.0,
        preset: 0,
        main_dir: Vec2::new(0.84, 0.54).normalize(),
        strength: wind_profile_for_preset(0).strength(),
        manual_cooldown: 0.0,
        auto_activity: -1.0,
    });
}

/// Closed-form damped-spring gust pulse (gokayfem/glsl-studies):
/// Filters sin^8(phi/2) = (35 - 56 cos phi + 28 cos 2phi - 8 cos 3phi + cos 4phi) / 128
/// through a second-order damped oscillator (zeta = 0.24, r_n = n / 3.35),
/// yielding authentic asymmetric gust fronts + elastic post-gust springback.
#[inline]
fn damped_gust(phi: f32) -> f32 {
    const COEFFS: [(f32, f32); 4] = [(1.0, -56.0), (2.0, 28.0), (3.0, -8.0), (4.0, 1.0)];
    const ZETA: f32 = 0.24;
    let mut sum = 35.0f32;
    for (n, w) in COEFFS {
        let r = n / 3.35;
        let a = 1.0 - r * r;
        let b = 2.0 * ZETA * r;
        let inv = 1.0 / (a * a + b * b);
        let ang = n * phi;
        let h = (a * ang.cos() + b * ang.sin()) * inv;
        sum += w * h;
    }
    (sum / 128.0).clamp(0.0, 1.25)
}

#[inline]
fn hash21(x: f32, y: f32) -> f32 {
    let qx = x * 127.1 - (x * 127.1).floor();
    let qy = y * 311.7 - (y * 311.7).floor();
    let d = qx * (qx + 34.345) + qy * (qy + 34.345);
    let v = d * (qx + qy);
    v - v.floor()
}

#[inline]
fn smooth_noise(p: Vec2) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let a = hash21(i.x, i.y);
    let b = hash21(i.x + 1.0, i.y);
    let c = hash21(i.x, i.y + 1.0);
    let d = hash21(i.x + 1.0, i.y + 1.0);
    let lo = a + (b - a) * u.x;
    let hi = c + (d - c) * u.x;
    (lo + (hi - lo) * u.y) * 2.0 - 1.0
}

pub fn simulate(
    time: Res<Time>,
    mut wind: ResMut<WindField>,
    weather: Res<super::weather::WeatherState>,
    state: Res<super::SceneState>,
    mut images: ResMut<Assets<Image>>,
    cam: Single<&Transform, With<Camera3d>>,
) {
    let dt = time.delta_secs().min(0.05);
    wind.time += dt;
    let t = wind.time;

    // Slowly veer the prevailing wind angle over minutes so the field breathes organically.
    let base_angle = 0.56 + 0.24 * (t * 0.045).sin();
    let dir1 = Vec2::new(base_angle.cos(), base_angle.sin());
    let dir2 = Vec2::new((base_angle - 0.68).cos(), (base_angle - 0.68).sin());
    let perp1 = Vec2::new(-dir1.y, dir1.x);
    wind.main_dir = dir1;

    if wind.manual_cooldown > 0.0 {
        wind.manual_cooldown = (wind.manual_cooldown - dt).max(0.0);
    }

    let profile = if !state.smoke && wind.manual_cooldown <= 0.0 {
        let act = compute_organic_wind_activity(t, weather.overcast, weather.rain_intensity);
        wind.auto_activity = act;
        wind_profile_for_activity(act)
    } else {
        wind.auto_activity = -1.0;
        wind_profile_for_preset(wind.preset)
    };
    let WindProfile {
        base_gain,
        gust_gain,
        eddy_gain,
        speed_mul,
    } = profile;
    wind.strength = profile.strength();

    // Snap simulation center to texel grid so texels stay world-locked without shimmer.
    let step = WIND_SPAN / WIND_GRID as f32;
    let snapped = (cam.translation.xz() / step).floor() * step;
    wind.center = snapped;

    let half = WIND_SPAN * 0.5;

    // Recompute static terrain slope/ridge_boost table ONLY when the camera steps into a new wind texel
    // (eliminates 46,080 terrain_height / 322,560 snoise CPU calls every single frame!).
    if wind.cached_center != snapped {
        wind.cached_center = snapped;
        for gz in 0..WIND_GRID {
            let wz = snapped.y - half + (gz as f32 + 0.5) * step;
            for gx in 0..WIND_GRID {
                let wx = snapped.x - half + (gx as f32 + 0.5) * step;
                let p = Vec2::new(wx, wz);
                let h_c = terrain_height(p);
                let grad_x = (terrain_height(p + Vec2::new(4.0, 0.0))
                    - terrain_height(p - Vec2::new(4.0, 0.0)))
                    * 0.125;
                let grad_z = (terrain_height(p + Vec2::new(0.0, 4.0))
                    - terrain_height(p - Vec2::new(0.0, 4.0)))
                    * 0.125;
                let ridge_boost = (0.76 + (h_c / 26.0).clamp(-0.15, 0.55)).clamp(0.65, 1.35);
                wind.terrain_cache[gz * WIND_GRID + gx] = [ridge_boost, grad_x, grad_z];
            }
        }
    }

    let Some(img) = images.get_mut(&wind.texture) else {
        return;
    };
    let Some(data) = img.data.as_mut() else {
        return;
    };

    let inv_wl1 = std::f32::consts::TAU / 72.0; // primary rolling wave ~72 m wavelength
    let inv_wl2 = std::f32::consts::TAU / 44.0; // intersecting cross-swell ~44 m wavelength
    let phase_t1 = t * (0.62 * speed_mul);
    let phase_t2 = t * (0.84 * speed_mul);

    for gz in 0..WIND_GRID {
        let wz = snapped.y - half + (gz as f32 + 0.5) * step;
        for gx in 0..WIND_GRID {
            let wx = snapped.x - half + (gx as f32 + 0.5) * step;
            let p = Vec2::new(wx, wz);

            // Domain-warp the gust front so waves bend naturally instead of straight ruler stripes.
            let front_warp = smooth_noise(p * 0.020 - dir1 * (t * 0.06)) * 2.1;
            let phi1 = phase_t1 - p.dot(dir1) * inv_wl1 + front_warp;
            let phi2 = phase_t2 - p.dot(dir2) * inv_wl2 - front_warp * 0.65;

            let g1 = damped_gust(phi1.rem_euclid(std::f32::consts::TAU));
            let g2 = damped_gust(phi2.rem_euclid(std::f32::consts::TAU));

            // 2D curl eddy field (10-32 m swirling pockets drifting unhurriedly downwind).
            let ep = p * 0.042 - dir1 * (t * 0.15 * speed_mul);
            let e_dx = smooth_noise(ep + Vec2::new(0.25, 0.0)) - smooth_noise(ep - Vec2::new(0.25, 0.0));
            let e_dz = smooth_noise(ep + Vec2::new(0.0, 0.25)) - smooth_noise(ep - Vec2::new(0.0, 0.25));
            let curl = Vec2::new(e_dz, -e_dx) * (2.2 * eddy_gain);

            let [ridge_boost, gx_t, gz_t] = wind.terrain_cache[gz * WIND_GRID + gx];
            let grad = Vec2::new(gx_t, gz_t);
            let deflect = Vec2::new(-grad.y, grad.x) * (dir1.dot(grad) * 0.35);

            let gust_wave = (g1 * 0.68 + g2 * 0.32).clamp(0.0, 1.2);
            // LightweightVK gust fronts. The terrain, reeds and grass sample
            // one velocity field instead of hashing eight corners per vertex.
            let fronts = smooth_noise((p - dir1 * (7.0 * t)) * 0.006 + Vec2::new(3.0,1.0))
                + 0.5 * smooth_noise((p - dir1 * (9.0 * t)) * 0.017 + Vec2::new(1.0,8.0));
            let gain = (1.2 * (0.6 + 0.8 * fronts)).clamp(0.12,1.55);
            let vel = (dir1 * (base_gain + g1 * gust_gain)
                + dir2 * (g2 * gust_gain * 0.42)
                + perp1 * (smooth_noise(p * 0.031 + Vec2::new(t * 0.11, -t * 0.07)) * 0.28)
                + curl
                + deflect)
                * ridge_boost * gain;

            let idx = (gz * WIND_GRID + gx) * 8;
            let vals = [
                f32_to_f16_bits(vel.x),
                f32_to_f16_bits(vel.y),
                f32_to_f16_bits(gust_wave),
                f32_to_f16_bits(curl.length().min(1.0)),
            ];
            for (k, bits) in vals.into_iter().enumerate() {
                let bytes = bits.to_le_bytes();
                data[idx + k * 2] = bytes[0];
                data[idx + k * 2 + 1] = bytes[1];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn organic_wind_swells_with_weather_and_breathes() {
        let mut calm_min = 1.0f32;
        let mut calm_max = 0.0f32;
        for step in 0..120 {
            let v = compute_organic_wind_activity(step as f32, 0.0, 0.0);
            assert!((0.0..=1.0).contains(&v));
            calm_min = calm_min.min(v);
            calm_max = calm_max.max(v);
        }
        let calm_a = compute_organic_wind_activity(0.0, 0.0, 0.0);
        let overcast = compute_organic_wind_activity(0.0, 0.8, 0.0);
        let storm = compute_organic_wind_activity(0.0, 1.0, 1.0);

        assert!(
            calm_max - calm_min > 0.10,
            "calm wind should breathe over time (min={calm_min}, max={calm_max})"
        );
        assert!(overcast > calm_a + 0.15);
        assert!(storm > overcast + 0.25);
        assert!(storm > 0.90);
    }

    #[test]
    fn calm_default_wind_is_gentler_than_storm_gusts() {
        let gentle = wind_profile_for_preset(2);
        let default_breezy = wind_profile_for_preset(0);
        let storm_preset = wind_profile_for_preset(1);

        // Default breeze stays ~45-55% calmer than the old ~1.02 amplitude while keeping waves slow.
        assert!(
            default_breezy.strength() >= 0.42 && default_breezy.strength() <= 0.58,
            "default breezy strength should sit ~50% calmer (got {})",
            default_breezy.strength()
        );
        assert!(
            default_breezy.speed_mul <= 0.75,
            "default wave speed should be unhurried (got {})",
            default_breezy.speed_mul
        );
        assert!(gentle.strength() < default_breezy.strength());
        assert!(
            storm_preset.strength() > default_breezy.strength() * 2.6,
            "storm gusts should stay dramatically stronger than default breeze ({} vs {})",
            storm_preset.strength(),
            default_breezy.strength()
        );
        assert!(storm_preset.speed_mul >= 1.35);

        // Auto clear weather stays serene while rain storms surge sharply.
        let clear_act = compute_organic_wind_activity(0.0, 0.0, 0.0);
        let storm_act = compute_organic_wind_activity(0.0, 1.0, 1.0);
        let clear_prof = wind_profile_for_activity(clear_act);
        let storm_prof = wind_profile_for_activity(storm_act);
        assert!(
            clear_prof.strength() <= 0.55,
            "clear auto-wind should stay calm (got {})",
            clear_prof.strength()
        );
        assert!(
            storm_prof.strength() >= clear_prof.strength() * 3.0,
            "storm auto-wind should surge dramatically ({} vs {})",
            storm_prof.strength(),
            clear_prof.strength()
        );
    }
}
