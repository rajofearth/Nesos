//! Bevy 0.17.3 custom Opaque3d GPU-instanced grass pipeline.
//! Renders ~200,000+ individual curved grass blades + wildflower/oat plumes from ONE tiny
//! 3-blade fanned tuft mesh per LOD ring in just 3 draw calls — zero alpha discard,
//! zero StandardMaterial overhead, full Adreno X1-45 Early-Z / LRZ speed!

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    core_pipeline::core_3d::{Opaque3d, Opaque3dBatchSetKey, Opaque3dBinKey},
    ecs::system::{SystemChangeTick, SystemParamItem, lifetimeless::*},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{
        MeshPipeline, MeshPipelineKey, RenderMeshInstances, SetMeshBindGroup,
        SetMeshViewBindGroup, SetMeshViewBindingArrayBindGroup,
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        mesh::{RenderMesh, RenderMeshBufferInfo, allocator::MeshAllocator},
        render_asset::RenderAssets,
        render_phase::{
            AddRenderCommand, BinnedRenderPhaseType, DrawFunctions, InputUniformIndex, PhaseItem,
            RenderCommand, RenderCommandResult, SetItemPipeline, TrackedRenderPass,
            ViewBinnedRenderPhases,
        },
        render_resource::{
            BindGroup, BindGroupEntries, BindGroupLayout, BindGroupLayoutEntries, BindingResource,
            BindingType, Buffer, BufferBindingType, BufferInitDescriptor, BufferUsages,
            PipelineCache, RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor,
            ShaderStages, ShaderType, SpecializedMeshPipeline, SpecializedMeshPipelineError,
            SpecializedMeshPipelines, TextureSampleType, TextureViewDimension,
        },
        renderer::RenderDevice,
        sync_world::MainEntity,
        texture::GpuImage,
        view::{ExtractedView, Msaa},
    },
};

#[derive(ShaderType, Clone, Copy, Debug)]
pub struct GrassUniforms {
    pub lighting: Vec4,
    pub sky_state: Vec4,
    pub focus: Vec4,
    pub ring: Vec4,
    pub style: Vec4,
    pub contact: Vec4,
    pub trail: [Vec4; 4],
}

#[derive(Component, Clone, ExtractComponent)]
pub struct GrassRing {
    pub instance_count: u32,
    pub uniforms: GrassUniforms,
    pub wind_tex: Handle<Image>,
    pub clouds_tex: Handle<Image>,
}

/// Build one reusable opaque grass tuft mesh containing `blades` fanned strands
/// (`segments` vertical bands each).
/// Vertex position encodes `(across [-1..1], t [0..1], blade_index as f32)` so the
/// vertex shader fans each strand with its own angle, height, lean, and color
/// while evaluating terrain height, Voronoi clumping, and wind only ONCE per tuft!
pub fn build_tuft_mesh(blades: usize, segments: usize) -> Mesh {
    let verts_per_blade = segments * 2 + 1;
    let mut positions = Vec::with_capacity(blades * verts_per_blade);
    let mut indices = Vec::with_capacity(blades * (segments * 2 - 1) * 3);

    for b in 0..blades {
        let base = positions.len() as u32;
        let bz = b as f32;
        for s in 0..segments {
            let t = s as f32 / segments as f32;
            positions.push([-1.0, t, bz]);
            positions.push([1.0, t, bz]);
        }
        positions.push([0.0, 1.0, bz]);

        for s in 0..segments - 1 {
            let a = base + (s * 2) as u32;
            let b0 = a + 1;
            let c = a + 2;
            let d = a + 3;
            indices.extend([a, b0, c, b0, d, c]);
        }
        let last_l = base + ((segments - 1) * 2) as u32;
        let last_r = last_l + 1;
        let tip = base + (segments * 2) as u32;
        indices.extend([last_l, last_r, tip]);
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

pub struct DownsGrassPlugin;

impl Plugin for DownsGrassPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractComponentPlugin::<GrassRing>::default());
    }

    fn finish(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .add_render_command::<Opaque3d, DrawDownsGrass>()
            .init_resource::<DownsGrassPipeline>()
            .init_resource::<SpecializedMeshPipelines<DownsGrassPipeline>>()
            .add_systems(
                Render,
                (
                    prepare_grass_bind_groups.in_set(RenderSystems::PrepareBindGroups),
                    queue_grass.in_set(RenderSystems::Queue),
                ),
            );
    }
}

#[derive(Resource)]
struct DownsGrassPipeline {
    shader: Handle<Shader>,
    mesh_pipeline: MeshPipeline,
    grass_layout: BindGroupLayout,
    sampler: Sampler,
}

impl FromWorld for DownsGrassPipeline {
    fn from_world(world: &mut World) -> Self {
        let render_device = world.resource::<RenderDevice>();
        let mesh_pipeline = world.resource::<MeshPipeline>().clone();
        let shader = world.resource::<AssetServer>().load("downs_grass.wgsl");

        let grass_layout = render_device.create_bind_group_layout(
            "downs_grass_bind_group_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::VERTEX_FRAGMENT,
                (
                    BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: Some(GrassUniforms::min_size()),
                    },
                    BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    BindingType::Sampler(SamplerBindingType::Filtering),
                ),
            ),
        );

        let sampler = render_device.create_sampler(&SamplerDescriptor {
            label: Some("downs_grass_linear_sampler"),
            address_mode_u: bevy::render::render_resource::AddressMode::Repeat,
            address_mode_v: bevy::render::render_resource::AddressMode::Repeat,
            mag_filter: bevy::render::render_resource::FilterMode::Linear,
            min_filter: bevy::render::render_resource::FilterMode::Linear,
            ..default()
        });

        Self {
            shader,
            mesh_pipeline,
            grass_layout,
            sampler,
        }
    }
}

impl SpecializedMeshPipeline for DownsGrassPipeline {
    type Key = MeshPipelineKey;

    fn specialize(
        &self,
        key: Self::Key,
        layout: &MeshVertexBufferLayoutRef,
    ) -> Result<RenderPipelineDescriptor, SpecializedMeshPipelineError> {
        let mut desc = self.mesh_pipeline.specialize(key, layout)?;
        desc.label = Some("downs_grass_instanced_pipeline".into());
        desc.layout.push(self.grass_layout.clone());
        desc.vertex.shader = self.shader.clone();
        desc.vertex.buffers = vec![
            layout
                .0
                .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?,
        ];
        if let Some(frag) = desc.fragment.as_mut() {
            frag.shader = self.shader.clone();
        }
        desc.primitive.cull_mode = None;
        Ok(desc)
    }
}

#[derive(Component)]
struct GrassPrepared {
    _uniform_buffer: Buffer,
    bind_group: BindGroup,
}

fn prepare_grass_bind_groups(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    pipeline: Res<DownsGrassPipeline>,
    gpu_images: Res<RenderAssets<GpuImage>>,
    query: Query<(Entity, &GrassRing)>,
) {
    for (entity, ring) in &query {
        let (Some(wind_gpu), Some(clouds_gpu)) = (
            gpu_images.get(&ring.wind_tex),
            gpu_images.get(&ring.clouds_tex),
        ) else {
            continue;
        };

        let mut enc = bevy::render::render_resource::encase::UniformBuffer::new(Vec::new());
        enc.write(&ring.uniforms).unwrap();
        let buffer = render_device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("downs_grass_uniform_buffer"),
            contents: enc.as_ref(),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        });

        let bind_group = render_device.create_bind_group(
            "downs_grass_bind_group",
            &pipeline.grass_layout,
            &BindGroupEntries::sequential((
                buffer.as_entire_binding(),
                BindingResource::TextureView(&wind_gpu.texture_view),
                BindingResource::TextureView(&clouds_gpu.texture_view),
                BindingResource::Sampler(&pipeline.sampler),
            )),
        );

        commands.entity(entity).insert(GrassPrepared {
            _uniform_buffer: buffer,
            bind_group,
        });
    }
}

type DrawDownsGrass = (
    SetItemPipeline,
    SetMeshViewBindGroup<0>,
    SetMeshViewBindingArrayBindGroup<1>,
    SetMeshBindGroup<2>,
    SetDownsGrassBindGroup<3>,
    DrawDownsGrassCommand,
);

struct SetDownsGrassBindGroup<const I: usize>;
impl<P: PhaseItem, const I: usize> RenderCommand<P> for SetDownsGrassBindGroup<I> {
    type Param = ();
    type ViewQuery = ();
    type ItemQuery = Read<GrassPrepared>;

    #[inline]
    fn render<'w>(
        _item: &P,
        _view: (),
        prepared: Option<&'w GrassPrepared>,
        _param: SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let Some(prepared) = prepared else {
            return RenderCommandResult::Skip;
        };
        pass.set_bind_group(I, &prepared.bind_group, &[]);
        RenderCommandResult::Success
    }
}

struct DrawDownsGrassCommand;
impl<P: PhaseItem> RenderCommand<P> for DrawDownsGrassCommand {
    type Param = (
        SRes<RenderAssets<RenderMesh>>,
        SRes<RenderMeshInstances>,
        SRes<MeshAllocator>,
    );
    type ViewQuery = ();
    type ItemQuery = Read<GrassRing>;

    #[inline]
    fn render<'w>(
        item: &P,
        _view: (),
        ring: Option<&'w GrassRing>,
        (meshes, render_mesh_instances, mesh_allocator): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let Some(ring) = ring else {
            return RenderCommandResult::Skip;
        };
        let Some(mesh_instance) = render_mesh_instances.render_mesh_queue_data(item.main_entity())
        else {
            return RenderCommandResult::Skip;
        };
        let mesh_id = mesh_instance.mesh_asset_id;
        let Some(gpu_mesh) = meshes.into_inner().get(mesh_id) else {
            return RenderCommandResult::Skip;
        };
        let mesh_allocator = mesh_allocator.into_inner();
        let Some(vslice) = mesh_allocator.mesh_vertex_slice(&mesh_id) else {
            return RenderCommandResult::Skip;
        };

        pass.set_vertex_buffer(0, vslice.buffer.slice(..));
        match &gpu_mesh.buffer_info {
            RenderMeshBufferInfo::Indexed {
                index_format,
                count,
            } => {
                let Some(islice) = mesh_allocator.mesh_index_slice(&mesh_id) else {
                    return RenderCommandResult::Skip;
                };
                pass.set_index_buffer(islice.buffer.slice(..), 0, *index_format);
                pass.draw_indexed(
                    islice.range.start..(islice.range.start + count),
                    vslice.range.start as i32,
                    0..ring.instance_count,
                );
            }
            RenderMeshBufferInfo::NonIndexed => {
                pass.draw(vslice.range.clone(), 0..ring.instance_count);
            }
        }
        RenderCommandResult::Success
    }
}

#[allow(clippy::too_many_arguments)]
fn queue_grass(
    ticks: SystemChangeTick,
    opaque_draw_functions: Res<DrawFunctions<Opaque3d>>,
    grass_pipeline: Res<DownsGrassPipeline>,
    mut pipelines: ResMut<SpecializedMeshPipelines<DownsGrassPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    meshes: Res<RenderAssets<RenderMesh>>,
    render_mesh_instances: Res<RenderMeshInstances>,
    rings: Query<(Entity, &MainEntity), (With<GrassRing>, With<GrassPrepared>)>,
    mut opaque_render_phases: ResMut<ViewBinnedRenderPhases<Opaque3d>>,
    views: Query<(&ExtractedView, &Msaa)>,
) {
    let draw_function = opaque_draw_functions.read().id::<DrawDownsGrass>();
    for (view, msaa) in &views {
        let Some(opaque_phase) = opaque_render_phases.get_mut(&view.retained_view_entity) else {
            continue;
        };
        let msaa_key = MeshPipelineKey::from_msaa_samples(msaa.samples());
        let view_key = msaa_key | MeshPipelineKey::from_hdr(view.hdr);

        for (render_entity, main_entity) in &rings {
            let Some(mesh_instance) = render_mesh_instances.render_mesh_queue_data(*main_entity)
            else {
                continue;
            };
            let Some(mesh) = meshes.get(mesh_instance.mesh_asset_id) else {
                continue;
            };
            let key =
                view_key | MeshPipelineKey::from_primitive_topology(mesh.primitive_topology());
            let Ok(pipeline_id) =
                pipelines.specialize(&pipeline_cache, &grass_pipeline, key, &mesh.layout)
            else {
                continue;
            };
            opaque_phase.add(
                Opaque3dBatchSetKey {
                    draw_function,
                    pipeline: pipeline_id,
                    material_bind_group_index: Some(render_entity.index()),
                    vertex_slab: default(),
                    index_slab: None,
                    lightmap_slab: None,
                },
                Opaque3dBinKey {
                    asset_id: mesh_instance.mesh_asset_id.into(),
                },
                (render_entity, *main_entity),
                InputUniformIndex::default(),
                BinnedRenderPhaseType::NonMesh,
                ticks.this_run(),
            );
        }
    }
}

pub fn spawn_rings(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    wind_tex: Handle<Image>,
    clouds_tex: Handle<Image>,
) {
    // 3-blade fanned tufts per GPU instance -> 3x lush density for zero extra instancing overhead!
    let near_mesh = meshes.add(build_tuft_mesh(4, 3)); // 4 fanned blades/tuft (28 verts, 20 tris)
    let mid_mesh = meshes.add(build_tuft_mesh(3, 2)); // 3 blades/tuft (15 verts, 9 tris)
    let plume_mesh = meshes.add(build_tuft_mesh(2, 3)); // 2 golden seed stalks / flowers per tuft

    let base_uniforms = GrassUniforms {
        lighting: Vec4::new(0.55, 0.42, -0.72, 1.0),
        sky_state: Vec4::new(0.0, 0.0, 0.50, 1.0),
        focus: Vec4::ZERO,
        ring: Vec4::ZERO,
        style: Vec4::ZERO,
        contact: Vec4::ZERO,
        trail: [Vec4::ZERO; 4],
    };

    // Ring 0 (Near, 0-34 m): 190x190 = 36,100 tufts x 4 blades = 144,400 lush curved blades
    // Ring 1 (Mid, 26-112 m): 168x168 = 28,224 tufts x 3 blades = 84,672 mid-distance blades
    // Ring 2 (Seed Plumes & Wildflowers, 0-42 m): 96x96 = 9,216 tufts x 2 stalks = 18,432 plumes/blooms
    for (name, mesh, grid_side, spacing, min_r, max_r, width_mul, height_mul, mode, fade_span) in [
        ("Grass Near Ring", near_mesh, 190u32, 0.34f32, 0.0f32, 34.0f32, 1.05f32, 1.08f32, 0.0f32, 7.0f32),
        ("Grass Mid Ring", mid_mesh, 168u32, 1.24f32, 25.0f32, 112.0f32, 2.05f32, 1.12f32, 1.0f32, 24.0f32),
        ("Grass Plumes & Flowers", plume_mesh, 96u32, 0.82f32, 0.0f32, 42.0f32, 0.72f32, 1.42f32, 2.0f32, 10.0f32),
    ] {
        let mut uniforms = base_uniforms;
        uniforms.ring = Vec4::new(grid_side as f32, spacing, min_r, max_r);
        uniforms.style = Vec4::new(width_mul, height_mul, mode, fade_span);
        commands.spawn((
            Name::new(name),
            Mesh3d(mesh),
            Transform::IDENTITY,
            NoFrustumCulling,
            GrassRing {
                instance_count: grid_side * grid_side,
                uniforms,
                wind_tex: wind_tex.clone(),
                clouds_tex: clouds_tex.clone(),
            },
        ));
    }
}
