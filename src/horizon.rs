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
    // Two gentle, distant rolling hillside rings well past the streamed terrain.
    // Smooth low-elevation contours avoid the painted alpine curtain look and
    // let real 3D hills, hedgerows, and clouds own the skyline.
    let mut pos: Vec<[f32; 3]> = vec![];
    let mut normals: Vec<[f32; 3]> = vec![];
    let mut colors: Vec<[f32; 4]> = vec![];
    let mut uv: Vec<[f32; 2]> = vec![];
    let mut indices: Vec<u32> = vec![];
    // (radius, base height, undulation amplitude, seed, base meadow/wood tint, haze depth)
    for (radius, base, amp, seed, tint, haze) in [
        (305., 5.5, 11.5, 4.3, [0.095, 0.145, 0.068], 0.34),
        (420., 10.0, 17.5, -13.7, [0.105, 0.145, 0.115], 0.68),
    ] {
        const SEG: u32 = 768;
        const ROWS: u32 = 7;
        let first = pos.len() as u32;
        for i in 0..=SEG {
            let a = i as f32 / SEG as f32 * std::f32::consts::TAU;
            let (dx, dz) = (a.cos(), a.sin());
            let n1 = crate::world::noise(dx * 2.2 + seed, dz * 2.2 - seed * 0.6);
            let n2 = crate::world::noise(dx * 5.4 - seed * 1.1, dz * 5.4 + seed);
            let n3 = crate::world::noise(dx * 12.0 + seed * 2.3, dz * 12.0 - seed);
            let peak = (base + amp * (0.50 + 0.50 * n1) + amp * 0.24 * n2 + amp * 0.08 * n3)
                .max(base * 0.4);
            for j in 0..ROWS {
                let v = j as f32 / (ROWS - 1) as f32;
                let swell = crate::world::noise(dx * 18. + seed + v * 1.2, dz * 18. - v * 1.1);
                let radius_at = radius * (0.86 + 0.14 * v) + swell * 2.2;
                let y = if j == 0 {
                    -36.
                } else {
                    -2.5 + (peak + 2.5) * v + swell * 0.85 * v
                };
                pos.push([dx * radius_at, y, dz * radius_at]);
                normals.push([0.; 3]);
                let shade = 0.82 + 0.18 * v + 0.10 * n2;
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
