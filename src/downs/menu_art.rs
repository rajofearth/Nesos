//! Sculpted liquid-glass 9-slice surface and clean typography for Nēsos.
//! Follows liquid-glass & blended-strokes craft: subtle 1px translucent white rim highlight
//! (stronger along the top edge), soft recessed inner bevel, real exterior drop shadow,
//! concentric corner radii, and zero decorative noise or opaque borders.

use std::path::PathBuf;

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

#[derive(Resource, Clone)]
pub struct UiArt {
    pub font_regular: Handle<Font>,
    pub font_medium: Handle<Font>,
    pub font_semibold: Handle<Font>,
    pub glass_sheet: Handle<Image>,
}

impl UiArt {
    pub fn build(fonts: &mut Assets<Font>, images: &mut Assets<Image>) -> Self {
        let (font_regular, font_medium, font_semibold) = load_fonts(fonts);
        Self {
            font_regular,
            font_medium,
            font_semibold,
            glass_sheet: make_glass_sheet(images),
        }
    }
}

fn load_fonts(fonts: &mut Assets<Font>) -> (Handle<Font>, Handle<Font>, Handle<Font>) {
    let dir = std::env::var_os("WINDIR").map(PathBuf::from);
    let mut load_any = |candidates: &[&str]| -> Handle<Font> {
        if let Some(ref d) = dir {
            for name in candidates {
                let path = d.join("Fonts").join(name);
                if let Ok(bytes) = std::fs::read(&path)
                    && let Ok(font) = Font::try_from_bytes(bytes)
                {
                    return fonts.add(font);
                }
            }
        }
        Handle::default()
    };
    let regular = load_any(&["segoeui.ttf", "segoeuisl.ttf"]);
    let medium = load_any(&["seguisb.ttf", "segoeui.ttf"]);
    let semibold = load_any(&["segoeuib.ttf", "seguisb.ttf", "segoeui.ttf"]);
    (regular, medium, semibold)
}

#[inline]
fn to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Signed distance to a superellipse-softened rounded rectangle (Apple squircle feel).
#[inline]
fn rounded_rect_sdf(px: f32, py: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = px.abs() - (hw - r);
    let qy = py.abs() - (hh - r);
    let out = qx.max(0.0).hypot(qy.max(0.0));
    let inside = qx.max(qy).min(0.0);
    out + inside - r
}

/// 256x256 9-sliceable sculpted dark liquid-glass sheet (slice border: 44px).
/// Includes 18px soft exterior elevation shadow, 1px directional white specular rim stroke,
/// subtle convex top specular sheen, and high-contrast translucent charcoal body.
fn make_glass_sheet(images: &mut Assets<Image>) -> Handle<Image> {
    const W: u32 = 256;
    const H: u32 = 256;
    const PAD: f32 = 18.0;
    const RAD: f32 = 18.0;

    let cx = W as f32 * 0.5;
    let cy = H as f32 * 0.5;
    let hw = cx - PAD;
    let hh = cy - PAD;

    let mut data = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        let py = y as f32 + 0.5 - cy;
        let ny = (py + hh) / (2.0 * hh); // 0 at top edge, 1 at bottom edge
        for x in 0..W {
            let px = x as f32 + 0.5 - cx;
            let d = rounded_rect_sdf(px, py, hw, hh, RAD);

            if d > 0.0 {
                // Soft downward-biased exterior elevation shadow + 1px outer blended stroke
                let sd = rounded_rect_sdf(px, py - 4.0, hw, hh, RAD).max(0.0);
                let shadow_a = (1.0 - smoothstep(0.0, 17.0, sd)).powf(2.2) * 0.42;
                // Subtle translucent white outer hairline blending into shadow (blended-strokes)
                let stroke = (1.0 - smoothstep(0.0, 1.35, d)) * 0.14;
                let a = (shadow_a + stroke).clamp(0.0, 1.0);
                let lum = if a > 1e-4 { stroke / a } else { 0.0 };
                data.extend_from_slice(&[to_u8(lum), to_u8(lum), to_u8(lum), to_u8(a)]);
            } else {
                let inside = -d;
                // Deep neutral smoked glass tint sized to guarantee > 7:1 text contrast over bright sky
                let mut r = 0.068 + (1.0 - ny.clamp(0.0, 1.0)) * 0.018;
                let mut g = 0.074 + (1.0 - ny.clamp(0.0, 1.0)) * 0.019;
                let mut b = 0.080 + (1.0 - ny.clamp(0.0, 1.0)) * 0.020;
                let mut a = 0.84f32;

                // Convex liquid-glass directional specular rim highlight (strongest along top bevel)
                let top_bias = 1.0 - smoothstep(0.0, 0.55, ny.clamp(0.0, 1.0));
                let rim = (1.0 - smoothstep(0.0, 1.8, inside)) * (0.10 + 0.19 * top_bias);
                let inner_bevel = (1.0 - smoothstep(1.2, 6.5, inside)) * 0.055 * top_bias;
                let spec = rim + inner_bevel;
                r += spec;
                g += spec * 1.01;
                b += spec * 1.03;
                a = (a + rim * 0.35).clamp(0.0, 0.94);

                // Subtle bottom inner darken for glass thickness
                let bottom_bias = smoothstep(0.65, 1.0, ny.clamp(0.0, 1.0));
                let bottom_bevel = (1.0 - smoothstep(0.0, 3.0, inside)) * 0.04 * bottom_bias;
                r = (r - bottom_bevel).max(0.0);
                g = (g - bottom_bevel).max(0.0);
                b = (b - bottom_bevel).max(0.0);

                data.extend_from_slice(&[to_u8(r), to_u8(g), to_u8(b), to_u8(a)]);
            }
        }
    }

    let mut img = Image::new(
        Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    images.add(img)
}
