use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{
        Extent3d, TextureDataOrder, TextureDimension, TextureFormat, TextureViewDescriptor,
        TextureViewDimension,
    },
};

fn cube(data: &[u8], size: u32, levels: u32) -> Image {
    let mut image = Image::new_uninit(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data.to_vec());
    image.data_order = TextureDataOrder::MipMajor;
    image.texture_descriptor.mip_level_count = levels;
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image.sampler = ImageSampler::linear();
    image
}

#[derive(Resource)]
pub struct Lighting {
    pub environment: EnvironmentMapLight,
    pub bark: Surface,
    pub ground: Surface,
    pub gravel: Surface,
}

pub struct Surface(Handle<Image>, Handle<Image>);

impl Surface {
    fn bake(images: &mut Assets<Image>, bytes: &[u8]) -> Self {
        let map = |normal: bool| {
            let mut data = Vec::with_capacity(512 * 512 * 6);
            for p in bytes.chunks_exact(4) {
                data.extend(if normal {
                    [p[0], p[1], 255, 255]
                } else {
                    [p[3], p[2], 0, 255]
                });
            }
            let mut size = 512;
            let mut base = 0;
            while size > 1 {
                let next = data.len();
                for y in (0..size).step_by(2) {
                    for x in (0..size).step_by(2) {
                        for k in 0..4 {
                            let at = base + 4 * (y * size + x) + k;
                            let sum: u32 = [0, 4, 4 * size, 4 * size + 4]
                                .iter()
                                .map(|&d| data[at + d] as u32)
                                .sum();
                            data.push((sum / 4) as u8);
                        }
                    }
                }
                base = next;
                size /= 2;
            }
            let mut image = Image::new_uninit(
                Extent3d {
                    width: 512,
                    height: 512,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                TextureFormat::Rgba8Unorm,
                RenderAssetUsages::RENDER_WORLD,
            );
            image.data = Some(data);
            image.texture_descriptor.mip_level_count = 10;
            image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                ..ImageSamplerDescriptor::linear()
            });
            image
        };
        Self(images.add(map(true)), images.add(map(false)))
    }

    pub fn apply(&self, mat: &mut StandardMaterial) {
        if std::env::args().any(|a| a == "--no-detail") {
            return;
        }
        mat.normal_map_texture = Some(self.0.clone());
        mat.metallic_roughness_texture = Some(self.1.clone());
        mat.occlusion_texture = Some(self.1.clone());
    }
}

impl FromWorld for Lighting {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self {
            environment: EnvironmentMapLight {
                diffuse_map: images.add(cube(
                    include_bytes!("../assets/forest_diffuse.bin"),
                    16,
                    1,
                )),
                specular_map: images.add(cube(
                    include_bytes!("../assets/forest_specular.bin"),
                    128,
                    8,
                )),
                intensity: 260.,
                ..default()
            },
            bark: Surface::bake(
                &mut images,
                include_bytes!("../assets/bark_brown_02.surface"),
            ),
            ground: Surface::bake(
                &mut images,
                include_bytes!("../assets/forest_ground_04.surface"),
            ),
            gravel: Surface::bake(
                &mut images,
                include_bytes!("../assets/coast_sand_rocks_02.surface"),
            ),
        }
    }
}

pub fn quality(c: &mut Commands, camera: Entity, cinematic: bool) {
    use bevy::{
        anti_alias::taa::TemporalAntiAliasing,
        light::VolumetricFog,
        pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
        post_process::motion_blur::MotionBlur,
    };
    let mut view = c.entity(camera);
    if cinematic {
        view.insert((
            TemporalAntiAliasing::default(),
            ScreenSpaceAmbientOcclusion {
                quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Low,
                ..default()
            },
            MotionBlur {
                shutter_angle: 0.16,
                samples: 3,
            },
            VolumetricFog {
                step_count: 16,
                jitter: 0.35,
                ambient_intensity: 0.04,
                ..default()
            },
        ));
    } else {
        view.remove::<(
            TemporalAntiAliasing,
            ScreenSpaceAmbientOcclusion,
            MotionBlur,
            VolumetricFog,
            bevy::render::camera::TemporalJitter,
            bevy::core_pipeline::prepass::DepthPrepass,
            bevy::core_pipeline::prepass::NormalPrepass,
            bevy::core_pipeline::prepass::MotionVectorPrepass,
        )>();
    }
}

#[test]
fn hdr_mips_fit() {
    let pixels: usize = (0..8).map(|i| (128usize >> i).pow(2)).sum();
    assert_eq!(
        include_bytes!("../assets/forest_specular.bin").len(),
        pixels * 6 * 8
    );
}
