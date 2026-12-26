//! Bevy 0.17.3 custom Opaque3d GPU-instanced multi-species meadow foliage pipeline.
//! Renders 6 distinct opaque botanical families (~320k+ blades, broadleaf herb rosettes,
//! drooping golden oat panicles, ecological-drift wildflower blossoms, and riverside
//! reeds/cattails) in just 6 draw calls — reading pre-baked terrain_tex + Voronoi clump_tex
//! for blazingly fast uncapped FPS on Adreno X1-45!

use std::f32::consts::TAU;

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
    pub field_focus: Vec4,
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
    pub terrain_tex: Handle<Image>,
    pub clump_tex: Handle<Image>,
    pub woods: Handle<Image>,
}

fn finish_mesh(pos: Vec<[f32; 3]>, extra: Vec<[f32; 4]>, idx: Vec<u32>) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, extra)
    .with_inserted_indices(Indices::U32(idx))
}

/// Ribbon tuft mesh where the vertex shader computes the Bezier curve / leaf arch.
/// `blades`: list of `(segments, strand_id, part_id)` (part_id: 0=upright/arch blade, 1=wide sprawling thatch).
fn build_ribbon_tuft(blades: &[(usize, f32, f32)]) -> Mesh {
    let mut pos = Vec::new();
    let mut extra = Vec::new();
    let mut idx = Vec::new();

    for &(segments, strand_id, part_id) in blades {
        let base = pos.len() as u32;
        for s in 0..segments {
            let t = s as f32 / segments as f32;
            pos.push([-1.0, t, strand_id]);
            extra.push([-1.0, t, strand_id, part_id]);
            pos.push([1.0, t, strand_id]);
            extra.push([1.0, t, strand_id, part_id]);
        }
        pos.push([0.0, 1.0, strand_id]);
        extra.push([0.0, 1.0, strand_id, part_id]);

        for s in 0..segments - 1 {
            let a = base + (s * 2) as u32;
            let b = a + 1;
            let c = a + 2;
            let d = a + 3;
            idx.extend([a, b, c, b, d, c]);
        }
        let l = base + ((segments - 1) * 2) as u32;
        let r = l + 1;
        let tip = base + (segments * 2) as u32;
        idx.extend([l, r, tip]);
    }
    finish_mesh(pos, extra, idx)
}

/// Species 1 (Close): 5-blade tight root-crown tuft (KCD2 + GEMI/bevy-grass arched strands) —
/// 1 low arching understory blade (2-seg = 3 tris) + 4 tall graceful curved strands (3-seg = 5 tris ea) = 23 tris!
fn build_fescue_close_mesh() -> Mesh {
    build_ribbon_tuft(&[
        (2, 0.0, 1.0), // low arched understory blade
        (3, 1.0, 0.0), // tall curved strand 1
        (3, 2.0, 0.0), // tall curved strand 2
        (3, 3.0, 0.0), // tall curved strand 3
        (3, 4.0, 2.0), // tall emergent strand with built-in tawny KCD2 seed tip!
    ])
}

/// Species 1 (Near): 3-blade curved root-crown tuft (3 x 2-seg = 9 tris -> 2x faster with smooth curve!).
fn build_fescue_near_mesh() -> Mesh {
    build_ribbon_tuft(&[
        (2, 0.0, 1.0),
        (2, 1.0, 0.0),
        (2, 2.0, 2.0),
    ])
}

/// Species 1 (Mid): 2-blade curved tuft (2 x 2-seg = 6 tris) for 25-130 m.
fn build_fescue_mid_mesh() -> Mesh {
    build_ribbon_tuft(&[(2, 0.0, 0.0), (2, 1.0, 2.0)])
}

/// Species 2: Broadleaf Meadow Herb Rosette (Dock / Plantain / Sorrel) —
/// 5 broad ovate leaves radiating outward close to the ground (2 segments each = 15 tris).
fn build_herb_rosette_mesh() -> Mesh {
    build_ribbon_tuft(&[
        (2, 0.0, 1.0),
        (2, 1.0, 1.0),
        (2, 2.0, 1.0),
        (2, 3.0, 1.0),
        (2, 4.0, 1.0),
    ])
}

/// Helper: add a tapered 3D ribbon strip along a list of `(center, half_width_vec, t, part_id)`.
fn push_strip(
    pos: &mut Vec<[f32; 3]>,
    extra: &mut Vec<[f32; 4]>,
    idx: &mut Vec<u32>,
    pts: &[(Vec3, Vec3, f32)],
    part_id: f32,
) {
    let base = pos.len() as u32;
    for &(c, hw, t) in pts {
        pos.push((c - hw).to_array());
        extra.push([-1.0, t, 0.0, part_id]);
        pos.push((c + hw).to_array());
        extra.push([1.0, t, 0.0, part_id]);
    }
    for s in 0..pts.len() - 1 {
        let a = base + (s * 2) as u32;
        idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
    }
}

/// Species 3: Tall Golden Oat / Brome Seed Panicle (normalized unit height ~1.0).
/// 1 slender curved culm + 4 drooping diamond spikelet lozenges along the upper third (14 tris!).
fn build_oat_panicle_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut extra = Vec::new();
    let mut idx = Vec::new();

    let dir = Vec3::new(0.2f32.cos(), 0.0, 0.2f32.sin());
    let side = Vec3::new(-dir.z, 0.0, dir.x);
    let mut spine = Vec::new();
    for s in 0..=3 {
        let t = s as f32 / 3.0;
        let p = Vec3::Y * t + dir * (0.14 * t * t);
        let hw = side * (0.012 * (1.0 - 0.65 * t));
        spine.push((p, hw, t));
    }
    push_strip(&mut pos, &mut extra, &mut idx, &spine, 0.0);

    for k in 0..4 {
        let kt = 0.66 + (k as f32 / 4.0) * 0.32;
        let anchor = Vec3::Y * kt + dir * (0.14 * kt * kt);
        let sa = 0.2 + k as f32 * 2.39996;
        let sdir = Vec3::new(sa.cos(), 0.0, sa.sin());
        let sside = Vec3::new(-sdir.z, 0.0, sdir.x);
        let out_top = anchor + sdir * 0.042 + Vec3::Y * 0.022;
        let mid = out_top + sdir * 0.028 - Vec3::Y * 0.032;
        let tip = mid + sdir * 0.018 - Vec3::Y * 0.062;
        let w = 0.0135;
        let b0 = pos.len() as u32;
        for (pt, u) in [
            (out_top, 0.0f32),
            (mid - sside * w, -1.0),
            (mid + sside * w, 1.0),
            (tip, 0.0),
        ] {
            pos.push(pt.to_array());
            extra.push([u, kt, k as f32, 2.0]);
        }
        idx.extend([b0, b0 + 1, b0 + 2, b0 + 1, b0 + 3, b0 + 2]);
    }
    finish_mesh(pos, extra, idx)
}

/// Species 4: Ecological-Drift Wildflower Cluster (normalized unit height ~1.0).
/// 2 stems + 2 open 5-petal star blossom cups with raised pollen centers (30 tris!).
fn build_flower_cluster_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut extra = Vec::new();
    let mut idx = Vec::new();

    for (ox, oz, h, tilt_ang) in [(0.0f32, 0.0f32, 1.0f32, 0.4f32), (0.16, 0.09, 0.80, 2.6)] {
        let dir = Vec3::new(tilt_ang.cos(), 0.0, tilt_ang.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let root = Vec3::new(ox, 0.0, oz);
        let head = root + Vec3::Y * h + dir * (0.14 * h);

        let stem = [(root, side * 0.011, 0.0), (head, side * 0.007, 1.0)];
        push_strip(&mut pos, &mut extra, &mut idx, &stem, 0.0);

        let petal_len = 0.095 * (0.8 + 0.25 * h);
        let petal_w = 0.036 * (0.8 + 0.25 * h);
        for p in 0..5 {
            let pa = tilt_ang + p as f32 * (TAU / 5.0);
            let pd = Vec3::new(pa.cos(), 0.0, pa.sin());
            let ps = Vec3::new(-pd.z, 0.0, pd.x);
            let p_mid = head + pd * (petal_len * 0.55) + Vec3::Y * (petal_len * 0.16);
            let p_tip = head + pd * petal_len + Vec3::Y * (petal_len * 0.04);
            let b0 = pos.len() as u32;
            for (pt, u) in [
                (head, 0.0),
                (p_mid - ps * petal_w, -1.0),
                (p_mid + ps * petal_w, 1.0),
                (p_tip, 0.0),
            ] {
                pos.push(pt.to_array());
                extra.push([u, 1.0, p as f32, 2.0]);
            }
            idx.extend([b0, b0 + 1, b0 + 2, b0 + 1, b0 + 3, b0 + 2]);
        }

        let cr = petal_len * 0.30;
        let c_top = head + Vec3::Y * (cr * 0.95);
        let b0 = pos.len() as u32;
        pos.push(c_top.to_array());
        extra.push([0.0, 1.0, 0.0, 3.0]);
        for s in 0..4 {
            let a = s as f32 * (TAU / 4.0);
            let rim = head + Vec3::new(a.cos() * cr, cr * 0.22, a.sin() * cr);
            pos.push(rim.to_array());
            extra.push([0.0, 1.0, 0.0, 3.0]);
        }
        for s in 0..4u32 {
            idx.extend([b0, b0 + 1 + s, b0 + 1 + ((s + 1) % 4)]);
        }
    }
    finish_mesh(pos, extra, idx)
}

/// Species 5: Riverside Tall Reeds, Sedges & Velvet Brown Cattails (normalized unit height ~1.0).
/// 3 stiff sword reed blades + 1 cattail stalk + 4-sided velvet brown cigar head (26 tris!).
fn build_reed_cattail_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut extra = Vec::new();
    let mut idx = Vec::new();

    for k in 0..3 {
        let a = k as f32 * (TAU / 3.0) + 0.35;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let root = dir * 0.055;
        let h = 0.80 + (k as f32 * 0.09);
        let pts = [
            (root, side * 0.025, 0.0),
            (root + Vec3::Y * (h * 0.52) + dir * 0.05, side * 0.019, 0.52),
            (root + Vec3::Y * h + dir * 0.18, side * 0.002, 1.0),
        ];
        push_strip(&mut pos, &mut extra, &mut idx, &pts, 0.0);
    }

    let side = Vec3::X;
    push_strip(
        &mut pos,
        &mut extra,
        &mut idx,
        &[(Vec3::ZERO, side * 0.010, 0.0), (Vec3::Y * 1.02, side * 0.004, 1.0)],
        0.0,
    );

    const SIDES: usize = 4;
    let rings = [(0.74f32, 0.008f32), (0.77, 0.024), (0.91, 0.024), (0.94, 0.007)];
    let base = pos.len() as u32;
    for &(ry, rad) in &rings {
        for s in 0..SIDES {
            let a = s as f32 * (TAU / SIDES as f32);
            pos.push([a.cos() * rad, ry, a.sin() * rad]);
            extra.push([0.0, ry, 0.0, 3.0]);
        }
    }
    for r in 0..rings.len() - 1 {
        let row0 = base + (r * SIDES) as u32;
        let row1 = row0 + SIDES as u32;
        for s in 0..SIDES as u32 {
            let sn = (s + 1) % SIDES as u32;
            idx.extend([row0 + s, row0 + sn, row1 + s, row0 + sn, row1 + sn, row1 + s]);
        }
    }

    finish_mesh(pos, extra, idx)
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
                    // @binding(0): GrassUniforms
                    BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: Some(GrassUniforms::min_size()),
                    },
                    // @binding(1): wind_tex
                    BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    // @binding(2): clouds_tex
                    BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    // @binding(3): linear_sampler
                    BindingType::Sampler(SamplerBindingType::Filtering),
                    // @binding(4): terrain_tex (Rgba16Float height+normal+puddle)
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
                    // @binding(6): tree shadows
                    BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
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
        desc.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(1),
        ])?];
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
        let (Some(wind_gpu), Some(clouds_gpu), Some(terrain_gpu), Some(clump_gpu), Some(woods_gpu)) = (
            gpu_images.get(&ring.wind_tex),
            gpu_images.get(&ring.clouds_tex),
            gpu_images.get(&ring.terrain_tex),
            gpu_images.get(&ring.clump_tex),
            gpu_images.get(&ring.woods),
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
                BindingResource::TextureView(&terrain_gpu.texture_view),
                BindingResource::TextureView(&clump_gpu.texture_view),
                BindingResource::TextureView(&woods_gpu.texture_view),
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
    terrain_tex: Handle<Image>,
    clump_tex: Handle<Image>,
) {
    let close_fescue = meshes.add(build_fescue_close_mesh());
    let near_fescue = meshes.add(build_fescue_near_mesh());
    let mid_fescue = meshes.add(build_fescue_mid_mesh());
    let herb_mesh = meshes.add(build_herb_rosette_mesh());
    let oat_mesh = meshes.add(build_oat_panicle_mesh());
    let flower_mesh = meshes.add(build_flower_cluster_mesh());
    let reed_mesh = meshes.add(build_reed_cattail_mesh());

    let base_uniforms = GrassUniforms {
        lighting: Vec4::new(0.68, 0.48, -0.55, 1.0),
        sky_state: Vec4::new(0.0, 0.0, 0.48, 1.0),
        focus: Vec4::ZERO,
        field_focus: Vec4::new(0.0, super::field::TERRAIN_SPAN, 0.0, super::wind::WIND_SPAN),
        ring: Vec4::ZERO,
        style: Vec4::ZERO,
        contact: Vec4::ZERO,
        trail: [Vec4::ZERO; 4],
    };

    // KCD2 + EnglandRPG + GEMI/bevy-grass hybrid meadow:
    //   Close (0-12.5 m, 360 deg centered): 106x106 @ 0.235 m x 6 curved blades in tight root crowns = ~109 strands/m^2!
    //   Near  (7.0-36 m, forward-shifted):  132x132 @ 0.39 m x 4 curved strands -> seamless KCD2 meadow wave!
    //   Mid   (26-130 m, forward-shifted):  136x136 @ 1.38 m x 2 curved strands -> sweeping hills!
    for (name, mesh, grid_side, spacing, min_r, max_r, width_mul, height_mul, mode, fade_span) in [
        ("Fescue Close Carpet", close_fescue, 102u32, 0.225f32, 0.0f32, 11.5f32, 1.0f32, 1.05f32, 0.0f32, 4.8f32),
        ("Fescue Near Ring", near_fescue, 134u32, 0.37f32, 6.8f32, 36.0f32, 1.38f32, 1.07f32, 0.0f32, 10.0f32),
        ("Fescue Mid Carpet", mid_fescue, 144u32, 1.18f32, 22.0f32, 124.0f32, 2.25f32, 1.06f32, 1.0f32, 32.0f32),
        ("Broadleaf Herb Rosettes", herb_mesh, 52u32, 0.86f32, 0.0f32, 26.0f32, 1.0f32, 1.0f32, 2.0f32, 7.0f32),
        ("Golden Oat Panicles", oat_mesh, 86u32, 0.78f32, 0.0f32, 48.0f32, 1.0f32, 1.08f32, 3.0f32, 14.0f32),
        ("Wildflower Drifts", flower_mesh, 72u32, 0.76f32, 0.0f32, 38.0f32, 1.0f32, 1.04f32, 4.0f32, 10.0f32),
        ("Riverside Reeds & Cattails", reed_mesh, 74u32, 1.42f32, 0.0f32, 72.0f32, 1.0f32, 1.06f32, 5.0f32, 14.0f32),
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
                terrain_tex: terrain_tex.clone(),
                clump_tex: clump_tex.clone(),
                woods: default(),
            },
        ));
    }
}
