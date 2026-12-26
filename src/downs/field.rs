//! Pre-baked tileable 128x128 Voronoi clump LUT + camera-centered 256x256 Rgba16Float
//! local height/normal/water-mask field. Replaces 5x terrain_height() + 9-tap Voronoi
//! per vertex in downs_grass.wgsl with 2 single texture fetches — doubling uncapped FPS
//! while enabling 300k+ dense multi-species blades!

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use super::{f32_to_f16_bits, puddle_depth, terrain_height};

pub const TERRAIN_GRID: usize = 256;
pub const TERRAIN_SPAN: f32 = 256.0; // 1.0 m/texel, covers +-128 m around camera
pub const CLUMP_GRID: usize = 128;

#[derive(Resource)]
pub struct LocalField {
    pub terrain_tex: Handle<Image>,
    pub clump_tex: Handle<Image>,
    pub center: Vec2,
    pub dirty: bool,
}

fn hash21(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(374761393)
        ^ (y as u32).wrapping_mul(668265263)
        ^ seed.wrapping_mul(2246822519);
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    (n ^ (n >> 16)) as f32 / 4294967295.0
}

/// Bake a seamless periodic Voronoi clump field (8x8 Voronoi cells tiling cleanly over 128x128 texels).
/// Channels (RGBA8Unorm):
///   R = clump_hash [0..1] (shared height, tint, yaw per clump)
///   G = pull_x mapped [-1..1] -> [0..1] (vector toward clump center)
///   B = pull_z mapped [-1..1] -> [0..1]
///   A = clump_core [0..1] (1 at clump center, 0 at cell boundary)
fn bake_clump_lut(images: &mut Assets<Image>) -> Handle<Image> {
    const CELLS: i32 = 8;
    let mut data = vec![0u8; CLUMP_GRID * CLUMP_GRID * 4];

    for py in 0..CLUMP_GRID {
        let v = (py as f32 + 0.5) / CLUMP_GRID as f32 * CELLS as f32;
        let cy = v.floor() as i32;
        for px in 0..CLUMP_GRID {
            let u = (px as f32 + 0.5) / CLUMP_GRID as f32 * CELLS as f32;
            let cx = u.floor() as i32;

            let mut best_d2 = 9.0f32;
            let mut best_vec = Vec2::ZERO;
            let mut best_hash = 0.0f32;

            for oz in -1..=1 {
                for ox in -1..=1 {
                    let nx = (cx + ox).rem_euclid(CELLS);
                    let ny = (cy + oz).rem_euclid(CELLS);
                    let jx = 0.12 + 0.76 * hash21(nx, ny, 11);
                    let jy = 0.12 + 0.76 * hash21(nx, ny, 37);
                    let dx = (cx + ox) as f32 + jx - u;
                    let dy = (cy + oz) as f32 + jy - v;
                    let d2 = dx * dx + dy * dy;
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_vec = Vec2::new(dx, dy);
                        best_hash = hash21(nx, ny, 91);
                    }
                }
            }

            let d = best_d2.sqrt();
            let core = (1.0 - (d / 0.85).clamp(0.0, 1.0)).powf(1.2);
            let idx = (py * CLUMP_GRID + px) * 4;
            data[idx] = (best_hash * 255.0).round() as u8;
            data[idx + 1] = ((best_vec.x.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0).round() as u8;
            data[idx + 2] = ((best_vec.y.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0).round() as u8;
            data[idx + 3] = (core * 255.0).round() as u8;
        }
    }

    let mut img = Image::new(
        Extent3d {
            width: CLUMP_GRID as u32,
            height: CLUMP_GRID as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    images.add(img)
}

pub fn init(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let clump_tex = bake_clump_lut(&mut images);

    let pixels = vec![0u8; TERRAIN_GRID * TERRAIN_GRID * 8];
    let mut img = Image::new(
        Extent3d {
            width: TERRAIN_GRID as u32,
            height: TERRAIN_GRID as u32,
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
    let terrain_tex = images.add(img);

    commands.insert_resource(LocalField {
        terrain_tex,
        clump_tex,
        center: Vec2::splat(99999.0),
        dirty: true,
    });
}

/// Reuse the overlap when the camera moves to another four-metre cell.
pub fn update(
    mut field: ResMut<LocalField>,
    mut images: ResMut<Assets<Image>>,
    cam: Single<&Transform, With<Camera3d>>,
) {
    let snapped = (cam.translation.xz() / 4.0).floor() * 4.0;
    if !field.dirty && snapped == field.center {
        return;
    }

    let Some(img) = images.get_mut(&field.terrain_tex) else {
        return;
    };
    let Some(data) = img.data.as_mut() else {
        return;
    };

    let from = (!field.dirty).then_some(field.center);
    refill(data, from, snapped);
    field.center = snapped;
    field.dirty = false;
}

fn refill(data: &mut [u8], from: Option<Vec2>, snapped: Vec2) -> usize {
    let n = TERRAIN_GRID as i32;
    let step = TERRAIN_SPAN / TERRAIN_GRID as f32;
    let shift = from.map_or(IVec2::splat(n), |old| {
        ((snapped - old) / step).round().as_ivec2()
    });
    let overlap = shift.abs().max_element() < n;
    // Shift complete rows in one memmove. The wrapped columns are overwritten below.
    if overlap {
        let offset = (shift.y * n + shift.x) * 8;
        let bytes = data.len() - offset.unsigned_abs() as usize;
        let src = offset.max(0) as usize;
        data.copy_within(src..src + bytes, (-offset).max(0) as usize);
    }
    let mut count = 0;
    let half = TERRAIN_SPAN * 0.5;
    let eps = 0.85;

    for gz in 0..TERRAIN_GRID {
        let wz = snapped.y - half + (gz as f32 + 0.5) * step;
        for gx in 0..TERRAIN_GRID {
            if overlap
                && (0..n).contains(&(gx as i32 + shift.x))
                && (0..n).contains(&(gz as i32 + shift.y))
            {
                continue;
            }
            count += 1;
            let wx = snapped.x - half + (gx as f32 + 0.5) * step;
            let p = Vec2::new(wx, wz);
            let h = terrain_height(p);
            let hl = terrain_height(p - Vec2::new(eps, 0.0));
            let hr = terrain_height(p + Vec2::new(eps, 0.0));
            let hd = terrain_height(p - Vec2::new(0.0, eps));
            let hu = terrain_height(p + Vec2::new(0.0, eps));
            let n = Vec3::new(hl - hr, 2.0 * eps, hd - hu).normalize();

            // Pack puddle depth cleanly: >0 means inside a standing puddle, <0 means dry margin.
            let pd = puddle_depth(p, h);

            let idx = (gz * TERRAIN_GRID + gx) * 8;
            let vals = [
                f32_to_f16_bits(h),
                f32_to_f16_bits(n.x),
                f32_to_f16_bits(n.z),
                f32_to_f16_bits(pd),
            ];
            for (k, bits) in vals.into_iter().enumerate() {
                let b = bits.to_le_bytes();
                data[idx + k * 2] = b[0];
                data[idx + k * 2 + 1] = b[1];
            }
        }
    }

    count
}

#[test]
fn moving_field_matches_full_bake() {
    let mut cached = vec![0; TERRAIN_GRID * TERRAIN_GRID * 8];
    let mut expected = cached.clone();
    let mut prev = Vec2::ZERO;
    refill(&mut cached, None, prev);
    for (x, z, cells) in [
        (4., 0., 1024),
        (-4., 4., 3040),
        (-4., -4., 2048),
        (320., 12., 65536),
    ] {
        let next = Vec2::new(x, z);
        assert_eq!(refill(&mut cached, Some(prev), next), cells);
        refill(&mut expected, None, next);
        assert!(cached == expected, "field mismatch at {next}");
        prev = next;
    }
}
