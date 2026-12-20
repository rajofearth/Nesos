use bevy::{
    light::NotShadowCaster, prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef,
};
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Sky {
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
pub fn spawn(mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<Sky>>) {
    c.spawn((
        crate::stream::Follow,
        Name::new("Sky"),
        Mesh3d(meshes.add(Sphere::new(500.).mesh().uv(48, 24))),
        MeshMaterial3d(mats.add(Sky { lighting: Vec4::Y })),
        NotShadowCaster,
    ));
}
