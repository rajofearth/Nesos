//! Project the hand lamp and foot contact shadow onto custom-shaded grass,
//! trees and terrain in one depth-aware HDR pass. Skip it in daylight first person.
use bevy::{
    core_pipeline::{
        FullscreenShader,
        core_3d::graph::{Core3d, Node3d},
    },
    ecs::query::QueryItem,
    prelude::*,
    render::{
        RenderApp, RenderStartup,
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        render_graph::{
            NodeRunError, RenderGraphContext, RenderGraphExt, RenderLabel, ViewNode, ViewNodeRunner,
        },
        render_resource::{
            binding_types::{
                texture_2d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer,
            },
            *,
        },
        renderer::{RenderContext, RenderDevice},
        view::{ViewDepthTexture, ViewTarget},
    },
};

#[derive(Component, Default, Clone, Copy, ExtractComponent, ShaderType)]
pub(crate) struct Pool {
    pub world_from_clip: Mat4,
    pub walker: Vec4,
    pub sun: Vec4,
    pub lamp: Vec4,
    pub beam: Vec4,
}

pub(super) fn install(app: &mut App) {
    app.add_plugins((
        ExtractComponentPlugin::<Pool>::default(),
        UniformComponentPlugin::<Pool>::default(),
    ));
    app.sub_app_mut(RenderApp)
        .add_systems(RenderStartup, prepare)
        .add_render_graph_node::<ViewNodeRunner<Illuminate>>(Core3d, LampPass)
        .add_render_graph_edges(
            Core3d,
            (
                Node3d::EndMainPass,
                LampPass,
                Node3d::StartMainPassPostProcessing,
            ),
        );
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
struct LampPass;

#[derive(Resource)]
struct Pipeline {
    layout_1x: BindGroupLayout,
    id_1x: CachedRenderPipelineId,
    layout_msaa: BindGroupLayout,
    id_msaa: CachedRenderPipelineId,
}

fn prepare(
    mut commands: Commands,
    device: Res<RenderDevice>,
    assets: Res<AssetServer>,
    triangle: Res<FullscreenShader>,
    cache: Res<PipelineCache>,
) {
    let shader = assets.load("downs_lamp.wgsl");
    let layout_1x = device.create_bind_group_layout(
        "lamp_1x",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: false }),
                texture_depth_2d(),
                uniform_buffer::<Pool>(true),
            ),
        ),
    );
    let id_1x = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("Lamp pool (1x)".into()),
        layout: vec![layout_1x.clone()],
        vertex: triangle.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: shader.clone(),
            targets: vec![Some(ColorTargetState {
                format: ViewTarget::TEXTURE_FORMAT_HDR,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });

    let layout_msaa = device.create_bind_group_layout(
        "lamp_msaa",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: false }),
                texture_depth_2d_multisampled(),
                uniform_buffer::<Pool>(true),
            ),
        ),
    );
    let id_msaa = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("Lamp pool (MSAA)".into()),
        layout: vec![layout_msaa.clone()],
        vertex: triangle.to_vertex_state(),
        fragment: Some(FragmentState {
            shader,
            shader_defs: vec!["MULTISAMPLED".into()],
            targets: vec![Some(ColorTargetState {
                format: ViewTarget::TEXTURE_FORMAT_HDR,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(Pipeline {
        layout_1x,
        id_1x,
        layout_msaa,
        id_msaa,
    });
}

#[derive(Default)]
struct Illuminate;

impl ViewNode for Illuminate {
    type ViewQuery = (
        &'static ViewTarget,
        &'static ViewDepthTexture,
        &'static Pool,
        &'static DynamicUniformIndex<Pool>,
    );

    fn run(
        &self,
        _: &mut RenderGraphContext,
        context: &mut RenderContext,
        (target, depth, settings, index): QueryItem<Self::ViewQuery>,
        world: &World,
    ) -> Result<(), NodeRunError> {
        if settings.walker.w == 0. && settings.lamp.w < 0.005 {
            return Ok(());
        }
        let pass = world.resource::<Pipeline>();
        let multisampled = depth.texture.sample_count() > 1;
        let (layout, pipeline_id) = if multisampled {
            (&pass.layout_msaa, pass.id_msaa)
        } else {
            (&pass.layout_1x, pass.id_1x)
        };
        let Some(pipeline) = world
            .resource::<PipelineCache>()
            .get_render_pipeline(pipeline_id)
        else {
            return Ok(());
        };
        let Some(uniform) = world
            .resource::<ComponentUniforms<Pool>>()
            .uniforms()
            .binding()
        else {
            return Ok(());
        };
        let surface = target.post_process_write();
        let group = context.render_device().create_bind_group(
            if multisampled { "lamp_msaa" } else { "lamp_1x" },
            layout,
            &BindGroupEntries::sequential((surface.source, depth.view(), uniform)),
        );
        let mut render = context.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("Lamp pool"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: surface.destination,
                depth_slice: None,
                resolve_target: None,
                ops: Operations::default(),
            })],
            ..default()
        });
        render.set_render_pipeline(pipeline);
        render.set_bind_group(0, &group, &[index.index()]);
        render.draw(0..3, 0..1);
        Ok(())
    }
}
