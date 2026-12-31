use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

// One tile of cloud density, shared by the sky and all shadow receivers.
// The same periodic lattice is sampled at each octave, including across seams.
fn density(uv: Vec2) -> f32 {
    let mut value = 0.;
    for (period, weight) in [(6, 0.53), (12, 0.27), (24, 0.13), (48, 0.07)] {
        let p = uv * period as f32;
        let i = p.floor().as_ivec2();
        let f = p - p.floor();
        let u = f * f * (Vec2::splat(3.) - 2. * f);
        let sample = |x, y| {
            let q = (i + IVec2::new(x, y)).rem_euclid(IVec2::splat(period));
            crate::world::noise((q.x + period) as f32, q.y as f32)
        };
        value += weight
            * sample(0, 0)
                .lerp(sample(1, 0), u.x)
                .lerp(sample(0, 1).lerp(sample(1, 1), u.x), u.y);
    }
    0.5 + value * 0.5
}

// Optical depth from a point in the atmosphere to space, in kilometres.
// Sample more densely at the origin to resolve low-altitude aerosol extinction.
fn transmission(altitude: f32, mu: f32) -> Vec3 {
    let r = 6360. + altitude;
    let b = r * mu;
    let distance = (b * b + (6460. - r) * (6460. + r)).sqrt() - b;
    let mut depth = Vec3::ZERO;
    for i in 0..48 {
        let a = distance * (i as f32 / 48.).powi(2);
        let z = distance * ((i + 1) as f32 / 48.).powi(2);
        let t = (a + z) * 0.5;
        let h = (r * r + t * (t + 2. * b)).sqrt() - 6360.;
        let molecular = Vec3::new(0.0058, 0.0135, 0.0331) * (-h / 8.).exp();
        let aerosol = 0.0044 * (-h / 1.2).exp();
        depth += (molecular + Vec3::splat(aerosol)) * (z - a);
    }
    (-depth).exp()
}

fn transmittance_lut() -> Image {
    let mut pixels = Vec::with_capacity(128 * 32 * 4);
    for y in 0..32 {
        for x in 0..128 {
            let rgb = transmission(100. * (y as f32 / 31.).powi(2), (x as f32 / 127.).powi(2));
            pixels.extend(rgb.to_array().map(|v| (v * 255.).round() as u8));
            pixels.push(255);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: 128,
            height: 32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

#[test]
fn low_sun_is_redder() {
    let horizon = transmission(0., 0.03);
    let zenith = transmission(0., 1.);
    assert!(horizon.cmplt(zenith).all());
    assert!(horizon.x / horizon.z > zenith.x / zenith.z);
    assert_eq!(transmission(100., 1.), Vec3::ONE);
}

#[derive(Resource)]
pub struct Weather {
    pub map: Handle<Image>,
    pub transmittance: Handle<Image>,
    drift: Vec2,
}

impl FromWorld for Weather {
    fn from_world(world: &mut World) -> Self {
        const N: u32 = 512;
        let data = (0..N * N)
            .map(|i| {
                let uv = (UVec2::new(i % N, i / N).as_vec2() + 0.5) / N as f32;
                (density(uv) * 255.).round() as u8
            })
            .collect();
        let mut image = Image::new(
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
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        Self {
            map: world.resource_mut::<Assets<Image>>().add(image),
            transmittance: world
                .resource_mut::<Assets<Image>>()
                .add(transmittance_lut()),
            drift: Vec2::ZERO,
        }
    }
}

impl Weather {
    pub fn advance(&mut self, dt: f32, wind: Vec2, t: f32, sun: Vec3, day: f32) -> (Vec4, Vec4) {
        self.drift = (self.drift + wind * dt * (5. / 512.)).rem_euclid(Vec2::ONE);
        let cover = 0.48 + 0.09 * (t * 0.018).sin();
        let sky = Vec4::new(self.drift.x, self.drift.y, cover, day);
        let projection = sun.xz() * (105. / (512. * sun.y.max(0.24)));
        let shadow = sky - projection.extend(0.).extend(0.);
        (sky, shadow)
    }
}

#[test]
fn clouds_tile_without_seams() {
    for p in [Vec2::ZERO, Vec2::new(0.37, 0.92), Vec2::new(-0.02, 1.11)] {
        assert!((density(p) - density(p + Vec2::ONE)).abs() < 0.00001);
    }
}
