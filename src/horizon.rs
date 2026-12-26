use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::Indices,
    prelude::*,
    render::render_resource::{AsBindGroup, PrimitiveTopology},
    shader::ShaderRef,
};
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Sky {
    #[texture(109)]
    #[sampler(110)]
    pub transmittance: Handle<Image>,
    #[texture(106)]
    #[sampler(107)]
    pub clouds: Handle<Image>,
    #[uniform(108)]
    pub sky_state: Vec4,
    #[uniform(0)]
    pub lighting: Vec4,
}
impl Material for Sky {
    fn fragment_shader() -> ShaderRef {
        "sky.wgsl".into()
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
pub struct Ridge {
    #[texture(106)]
    #[sampler(107)]
    pub clouds: Handle<Image>,
    #[uniform(108)]
    pub sky_state: Vec4,
    #[uniform(0)]
    pub lighting: Vec4,
}
impl Material for Ridge {
    fn fragment_shader() -> ShaderRef {
        "ridge.wgsl".into()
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
pub fn spawn(
    weather: Res<crate::weather::Weather>,
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<Sky>>,
    mut ridge_mats: ResMut<Assets<Ridge>>,
) {
    c.spawn((
        crate::stream::Follow,
        Name::new("Sky"),
        Mesh3d(meshes.add(Sphere::new(500.).mesh().uv(48, 24))),
        MeshMaterial3d(mats.add(Sky {
            transmittance: weather.transmittance.clone(),
            clouds: weather.map.clone(),
            sky_state: Vec4::ZERO,
            lighting: Vec4::Y,
        })),
        NotShadowCaster,
    ));
    // Three layered silhouette curtains beyond the streamed terrain. They ride
    // the same Follow offset as the sky sphere, so their azimuths stay fixed
    // in world directions while the rings stay centred on the player. Vertex
    // color RGB carries base forested tint, and alpha encodes haze depth so
    // ridge.wgsl blends each layer smoothly into sky.wgsl's horizon band.
    let mut pos: Vec<[f32; 3]> = vec![];
    let mut normals: Vec<[f32; 3]> = vec![];
    let mut colors: Vec<[f32; 4]> = vec![];
    let mut uv: Vec<[f32; 2]> = vec![];
    let mut indices: Vec<u32> = vec![];
    // (radius, base height, variation amplitude, noise seed, tint, haze depth)
    for (radius, base, amp, seed, tint, haze) in [
        (203., 13., 21., 3.7, [0.065, 0.115, 0.062], 0.18),
        (277., 25., 39., -11.3, [0.075, 0.125, 0.105], 0.45),
        (395., 41., 63., 21.9, [0.115, 0.165, 0.215], 0.78),
    ] {
        const SEG: u32 = 1536;
        const ROWS: u32 = 9;
        let first = pos.len() as u32;
        for i in 0..=SEG {
            let a = i as f32 / SEG as f32 * std::f32::consts::TAU;
            let (dx, dz) = (a.cos(), a.sin());
            let n1 = crate::world::noise(dx * 2.1 + seed, dz * 2.1 - seed * 0.7);
            let n2 = crate::world::noise(dx * 6.3 - seed * 1.3, dz * 6.3 + seed);
            let n3 = crate::world::noise(dx * 15. + seed * 2.9, dz * 15. - seed);
            let n4 = crate::world::noise(dx * 37. - seed * 0.4, dz * 37. + seed * 1.7);
            let top = (base
                + amp * (0.48 + 0.52 * n1)
                + amp * 0.25 * n2
                + amp * 0.10 * n3
                + amp * 0.04 * n4)
                .max(base * 0.45);
            let alpine = radius > 300.;
            let spine = (1. - n2.abs()).powi(3);
            let fracture = crate::world::noise(dx * 115. + seed, dz * 115.);
            let crag = crate::world::noise(dx * 265., dz * 265. + seed);
            let peak = if alpine {
                top * 1.36 + spine * 28. + n4 * 12. + fracture * 6. + crag * 2.8
            } else {
                top + fracture * 1.35 + crag * 0.85
            };
            for j in 0..ROWS {
                let v = j as f32 / (ROWS - 1) as f32;
                let gully = crate::world::noise(dx * 51. + seed + v * 2., dz * 51. - v * 1.8);
                let radius_at = radius * (0.81 + 0.19 * v) + gully * 3.5;
                let y = if j == 0 {
                    -38.
                } else {
                    peak * v + gully * (if alpine { 6. } else { 1.9 }) * v
                };
                pos.push([dx * radius_at, y, dz * radius_at]);
                normals.push([0.; 3]);
                let shade = 0.75 + 0.22 * v + 0.13 * n2 + gully * 0.09;
                colors.push([tint[0] * shade, tint[1] * shade, tint[2] * shade, haze]);
                uv.push([i as f32 / SEG as f32, v]);
            }
        }
        for i in 0..SEG {
            for j in 0..ROWS - 1 {
                let a = first + i * ROWS + j;
                let b = a + ROWS;
                for tri in [[a, b, a + 1], [a + 1, b, b + 1]] {
                    let [x, y, z] = tri.map(|k| Vec3::from(pos[k as usize]));
                    let n = (y - x).cross(z - x).normalize_or_zero();
                    for k in tri {
                        let old = Vec3::from(normals[k as usize]);
                        normals[k as usize] = (old + n).to_array();
                    }
                    indices.extend(tri);
                }
            }
        }
    }
    for n in &mut normals {
        *n = Vec3::from(*n).normalize_or_zero().to_array();
    }
    let ridges = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(indices));
    c.spawn((
        crate::stream::Follow,
        Name::new("Ridges"),
        Mesh3d(meshes.add(ridges)),
        MeshMaterial3d(ridge_mats.add(Ridge {
            clouds: weather.map.clone(),
            sky_state: Vec4::ZERO,
            lighting: Vec4::Y,
        })),
        NotShadowCaster,
    ));
}
