//! Real-time 2D spatial wind field simulation covering a 256 m x 256 m arena around the player.
//! Combines traveling damped-spring gust fronts (gokayfem/glsl-studies harmonics),
//! intersecting cross-wind bands, and terrain-deflected curl eddies into an Rgba16Float texture
//! sampled once per grass blade in downs_grass.wgsl and per pixel on distant hills/puddles.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use super::terrain_height;

pub const WIND_GRID: usize = 96;
pub const WIND_SPAN: f32 = 256.0;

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
}

impl WindField {
    pub fn preset_name(&self) -> &'static str {
        match self.preset {
            0 => "Breezy swells",
            1 => "Strong valley gusts",
            _ => "Gentle drift",
        }
    }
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
        strength: 1.0,
    });
}

#[inline]
fn f32_to_f16_bits(val: f32) -> u16 {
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

    let (base_gain, gust_gain, eddy_gain, speed_mul) = match wind.preset {
        1 => (0.82, 1.38, 0.58, 1.45),
        2 => (0.28, 0.52, 0.26, 0.68),
        _ => (0.48, 0.98, 0.42, 1.0),
    };
    wind.strength = base_gain + 0.55 * gust_gain;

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

    let inv_wl1 = std::f32::consts::TAU / 62.0; // primary sweeping wave ~62 m wavelength
    let inv_wl2 = std::f32::consts::TAU / 38.0; // intersecting cross-gust ~38 m wavelength
    let phase_t1 = t * (0.95 * speed_mul);
    let phase_t2 = t * (1.28 * speed_mul);

    for gz in 0..WIND_GRID {
        let wz = snapped.y - half + (gz as f32 + 0.5) * step;
        for gx in 0..WIND_GRID {
            let wx = snapped.x - half + (gx as f32 + 0.5) * step;
            let p = Vec2::new(wx, wz);

            // Domain-warp the gust front so waves bend naturally instead of straight ruler stripes.
            let front_warp = smooth_noise(p * 0.022 - dir1 * (t * 0.09)) * 2.1;
            let phi1 = phase_t1 - p.dot(dir1) * inv_wl1 + front_warp;
            let phi2 = phase_t2 - p.dot(dir2) * inv_wl2 - front_warp * 0.65;

            let g1 = damped_gust(phi1.rem_euclid(std::f32::consts::TAU));
            let g2 = damped_gust(phi2.rem_euclid(std::f32::consts::TAU));

            // 2D curl eddy field (8-28 m swirling pockets drifting downwind).
            let ep = p * 0.048 - dir1 * (t * 0.24 * speed_mul);
            let e_dx = smooth_noise(ep + Vec2::new(0.25, 0.0)) - smooth_noise(ep - Vec2::new(0.25, 0.0));
            let e_dz = smooth_noise(ep + Vec2::new(0.0, 0.25)) - smooth_noise(ep - Vec2::new(0.0, 0.25));
            let curl = Vec2::new(e_dz, -e_dx) * (2.2 * eddy_gain);

            let [ridge_boost, gx_t, gz_t] = wind.terrain_cache[gz * WIND_GRID + gx];
            let grad = Vec2::new(gx_t, gz_t);
            let deflect = Vec2::new(-grad.y, grad.x) * (dir1.dot(grad) * 0.35);

            let gust_wave = (g1 * 0.68 + g2 * 0.32).clamp(0.0, 1.2);
            let vel = (dir1 * (base_gain + g1 * gust_gain)
                + dir2 * (g2 * gust_gain * 0.42)
                + perp1 * (smooth_noise(p * 0.031 + Vec2::new(t * 0.11, -t * 0.07)) * 0.28)
                + curl
                + deflect)
                * ridge_boost;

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
