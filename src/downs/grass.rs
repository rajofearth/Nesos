//! Bevy 0.17.3 custom Opaque3d GPU-instanced multi-species meadow foliage pipeline.
//! Each fescue ring and companion species takes one draw.
//! Each view reuses a compact list of potentially visible planting cells.
//! Shared grass/flora wind shaping includes MIT-adapted broad gust fronts; see
//! `docs/third-party/lightweightvk_ai-grass-attribution.md`.

use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    core_pipeline::core_3d::{Opaque3d, Opaque3dBatchSetKey, Opaque3dBinKey},
    ecs::system::{SystemChangeTick, SystemParamItem, lifetimeless::*},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexBufferLayout},
    pbr::{
        MeshPipeline, MeshPipelineKey, RenderMeshInstances, SetMeshBindGroup,
        SetMeshViewBindGroup, SetMeshViewBindingArrayBindGroup, ViewKeyCache,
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
            BindingType, Buffer, BufferBindingType, BufferDescriptor, BufferInitDescriptor, BufferUsages,
            PipelineCache, RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor,
            ShaderStages, ShaderType, SpecializedMeshPipeline, SpecializedMeshPipelineError,
            SpecializedMeshPipelines, TextureSampleType, TextureViewDimension,
            VertexAttribute, VertexFormat, VertexStepMode,
        },
        renderer::{RenderDevice, RenderQueue},
        sync_world::MainEntity,
        texture::GpuImage,
        view::ExtractedView,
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
    pub uniforms: GrassUniforms,
    pub base_ring: Vec4,
    pub base_style: Vec4,
    pub density_keep: f32,
    pub wind_tex: Handle<Image>,
    pub clouds_tex: Handle<Image>,
    pub terrain_tex: Handle<Image>,
    pub clump_tex: Handle<Image>,
    pub woods: Handle<Image>,
}

/// Scales a ring's `(ring, style, density_keep)` smoothly for a quality budget without
/// introducing LOD overlap gaps or fold rings between Close -> Near -> Mid fescue.
pub fn scaled_ring_params(
    base_ring: Vec4,
    base_style: Vec4,
    budget: super::quality::GrassQualityBudget,
) -> (Vec4, Vec4, f32) {
    let [base_side, spacing, base_min_r, base_max_r] = base_ring.to_array();
    let [base_width, height_mul, mode, base_fade] = base_style.to_array();

    if (budget.fescue_distance - 1.0).abs() < 1e-4
        && (budget.flora_distance - 1.0).abs() < 1e-4
        && (budget.fescue_density - 1.0).abs() < 1e-4
        && (budget.flora_density - 1.0).abs() < 1e-4
        && (budget.blade_width_mul - 1.0).abs() < 1e-4
    {
        return (base_ring, base_style, 1.0);
    }

    if mode < 0.5 && base_min_r < 0.5 {
        // Fescue Close (mode 0, min_r = 0): keep WGSL 4.8 m handoff span intact.
        let max_r = (base_max_r * budget.fescue_distance).max(7.2);
        let side = (((max_r * 2.04) / spacing).ceil() + 2.0).min(base_side);
        (
            Vec4::new(side, spacing, 0.0, max_r),
            Vec4::new(base_width * budget.blade_width_mul, height_mul, mode, base_fade),
            budget.fescue_density,
        )
    } else if mode < 0.5 {
        // Fescue Near (mode 0, min_r > 0): anchor min_r to Close's max_r - 4.7 so WGSL's
        // hardcoded 4.8 m fade-in matches Close's 4.8 m fade-out with zero fold ring.
        let close_max = (11.5 * budget.fescue_distance).max(7.2);
        let min_r = (close_max - 4.7).max(2.4);
        let max_r = (base_max_r * budget.fescue_distance).max(min_r + 14.0);
        let fade_span = (base_fade * budget.fescue_distance).clamp(7.0, base_fade);
        let side = (((max_r * 1.42) / spacing).ceil() + 2.0).min(base_side);
        (
            Vec4::new(side, spacing, min_r, max_r),
            Vec4::new(base_width * budget.blade_width_mul, height_mul, mode, fade_span),
            budget.fescue_density,
        )
    } else if mode < 1.5 {
        // Fescue Mid (mode 1): anchor min_r to Near's max_r - 14.0 so WGSL's 13.0 m fade-in
        // overlaps Near's fade-out cleanly with zero gap.
        let close_max = (11.5 * budget.fescue_distance).max(7.2);
        let near_min = (close_max - 4.7).max(2.4);
        let near_max = (36.0 * budget.fescue_distance).max(near_min + 14.0);
        let min_r = (near_max - 14.0).max(10.0);
        let max_r = (base_max_r * budget.fescue_distance).max(min_r + 36.0);
        let fade_span = (base_fade * budget.fescue_distance).clamp(16.0, base_fade);
        let side = (((max_r * 1.42) / spacing).ceil() + 2.0).min(base_side);
        (
            Vec4::new(side, spacing, min_r, max_r),
            Vec4::new(base_width * budget.blade_width_mul, height_mul, mode, fade_span),
            budget.fescue_density,
        )
    } else {
        // Under-grass & ecological flora layers (all min_r = 0).
        let max_r = (base_max_r * budget.flora_distance).max(4.5);
        let fade_span = (base_fade * budget.flora_distance).clamp(2.0, max_r * 0.45);
        let centered = mode > 5.5 && mode < 7.5;
        let span_mul = if centered { 2.04 } else { 1.42 };
        let side = (((max_r * span_mul) / spacing).ceil() + 2.0).min(base_side);
        let width = if mode > 5.5 && mode < 6.5 {
            base_width * budget.blade_width_mul
        } else {
            base_width
        };
        (
            Vec4::new(side, spacing, 0.0, max_r),
            Vec4::new(width, height_mul, mode, fade_span),
            budget.flora_density,
        )
    }
}

/// Applies `preset` to every spawned `GrassRing` (safe to call at startup or live on `[Q]`).
pub fn apply_quality_preset(
    preset: super::quality::QualityPreset,
    rings: &mut Query<&mut GrassRing>,
) {
    let budget = preset.grass_budget();
    for mut ring in rings.iter_mut() {
        let (scaled_ring, scaled_style, density_keep) =
            scaled_ring_params(ring.base_ring, ring.base_style, budget);
        ring.uniforms.ring = scaled_ring;
        ring.uniforms.style = scaled_style;
        ring.density_keep = density_keep;
    }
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

/// Ribbon tuft mesh where the vertex shader evaluates the inextensible Cubic Bezier spine.
/// `blades`: list of `(segments, strand_id, part_id)` (part_id: 0=upright/arch blade, 1=wide sprawling thatch).
fn build_ribbon_tuft(blades: &[(usize, f32, f32)]) -> Mesh {
    let mut pos = Vec::new();
    let mut extra = Vec::new();
    let mut idx = Vec::new();

    for &(segments, strand_id, part_id) in blades {
        let base = pos.len() as u32;
        for s in 0..segments {
            let u = s as f32 / segments as f32;
            // Mildly pack knots into the curving upper half for smoother Cubic Bezier silhouettes.
            let t = if segments >= 3 {
                u * (0.86 + 0.14 * u)
            } else if segments == 2 {
                u * (0.94 + 0.06 * u)
            } else {
                u
            };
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

/// Species 1 (Close): 5-blade tight root-crown tuft with silky 6-segment Cubic Bezier foreground curves —
/// 1 low arching understory blade (4-seg = 7 tris) + 4 tall graceful curved strands (6-seg = 11 tris ea) = 51 tris.
fn build_fescue_close_mesh() -> Mesh {
    build_ribbon_tuft(&[
        (4, 0.0, 1.0), // low arched understory blade
        (6, 1.0, 0.0), // tall curved strand 1
        (6, 2.0, 0.0), // tall curved strand 2
        (6, 3.0, 0.0), // tall curved strand 3
        (6, 4.0, 2.0), // tall emergent strand with delicate tawny seed tip
    ])
}

/// Species 1 (Near): 3-blade curved root-crown tuft (3 x 3-seg = 15 tris -> smooth handoff with zero kinks).
fn build_fescue_near_mesh() -> Mesh {
    build_ribbon_tuft(&[
        (3, 0.0, 1.0),
        (3, 1.0, 0.0),
        (3, 2.0, 2.0),
    ])
}

/// Species 1 (Mid): 2-blade curved tuft (2 x 2-seg = 6 tris) for 25-130 m.
fn build_fescue_mid_mesh() -> Mesh {
    build_ribbon_tuft(&[(2, 0.0, 0.0), (2, 1.0, 2.0)])
}

/// Species 2: Broadleaf Meadow Clover Mats & Compact Ground Rosettes —
/// 5 rounded-tip 2-quad ovate/obovate leaves (20 tris, 30 verts) morphing between
/// 3-leaf clover clusters (+2 companion leaflets) and compact broadleaf rosettes hugging the soil.
fn build_herb_rosette_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut extra = Vec::new();
    let mut idx = Vec::new();

    for &(strand_id, part_id) in &[
        (0.0f32, 0.0f32),
        (1.0, 0.0),
        (2.0, 0.0),
        (3.0, 1.0),
        (4.0, 1.0),
    ] {
        let base = pos.len() as u32;
        for t in [0.0f32, 0.52, 0.96] {
            pos.push([-1.0, t, strand_id]);
            extra.push([-1.0, t, strand_id, part_id]);
            pos.push([1.0, t, strand_id]);
            extra.push([1.0, t, strand_id, part_id]);
        }
        for s in 0..2u32 {
            let a = base + s * 2;
            idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }
    finish_mesh(pos, extra, idx)
}

/// Species 6: Short Dense Ground-Hugging Under-Grass Carpet —
/// 5 gently arching 2-segment blades (15 tris): 3 low sprawling turf shoots (part_id=1)
/// + 2 short fine young shoots (part_id=0) filling bare soil gaps underneath tall fescue.
fn build_undergrass_mesh() -> Mesh {
    build_ribbon_tuft(&[
        (2, 0.0, 1.0),
        (2, 1.0, 1.0),
        (2, 2.0, 1.0),
        (2, 3.0, 0.0),
        (2, 4.0, 0.0),
    ])
}

/// Species 8: Damp-Ground Broad Sedge & Reddish Meadow Sorrel Tuft —
/// 4 wide arching 2-segment sedge blades (part_id=0) + 1 emergent 3-segment sorrel plume (part_id=2) = 17 tris.
fn build_sedge_tuft_mesh() -> Mesh {
    build_ribbon_tuft(&[
        (2, 0.0, 0.0),
        (2, 1.0, 0.0),
        (2, 2.0, 0.0),
        (2, 3.0, 0.0),
        (3, 4.0, 2.0),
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
/// 2 varied-height stems + 2 basal leaves + 2 attached 5-petal blossoms with domed centers (34 tris).
/// Every petal shares the exact `head` anchor of its stem so petals never detach or float.
fn build_flower_cluster_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut extra = Vec::new();
    let mut idx = Vec::new();

    for (k, la) in [0.9f32, 3.9f32].into_iter().enumerate() {
        let dir = Vec3::new(la.cos(), 0.0, la.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let root = Vec3::new(0.0, -0.02, 0.0);
        let mid = dir * 0.11 + Vec3::Y * 0.09;
        let tip = dir * 0.21 + Vec3::Y * 0.10;
        let b0 = pos.len() as u32;
        for (pt, u, tv) in [
            (root, 0.0f32, 0.0f32),
            (mid - side * 0.036, -1.0, 0.12),
            (mid + side * 0.036, 1.0, 0.12),
            (tip, 0.0, 0.18),
        ] {
            pos.push(pt.to_array());
            extra.push([u, tv, k as f32, 1.0]);
        }
        idx.extend([b0, b0 + 1, b0 + 2, b0 + 1, b0 + 3, b0 + 2]);
    }

    for (si, (ox, oz, h, tilt_ang)) in [
        (0.0f32, 0.0f32, 1.0f32, 0.35f32),
        (0.16, 0.10, 0.76, 2.65),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = Vec3::new(tilt_ang.cos(), 0.0, tilt_ang.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let root = Vec3::new(ox, -0.025, oz);
        let head = root + Vec3::Y * (h + 0.025) + dir * (0.14 * h);

        let stem = [(root, side * 0.011, 0.0), (head, side * 0.0065, h)];
        push_strip(&mut pos, &mut extra, &mut idx, &stem, 0.0);

        let petal_len = 0.104 * (0.80 + 0.24 * h);
        let petal_w = 0.038 * (0.80 + 0.24 * h);
        for p in 0..5 {
            let pa = tilt_ang + p as f32 * (TAU / 5.0);
            let pd = Vec3::new(pa.cos(), 0.0, pa.sin());
            let ps = Vec3::new(-pd.z, 0.0, pd.x);
            let p_mid = head + pd * (petal_len * 0.56) + Vec3::Y * (petal_len * 0.18);
            let p_tip = head + pd * petal_len + Vec3::Y * (petal_len * 0.05);
            let b0 = pos.len() as u32;
            for (pt, u) in [
                (head, 0.0),
                (p_mid - ps * petal_w, -1.0),
                (p_mid + ps * petal_w, 1.0),
                (p_tip, 0.0),
            ] {
                pos.push(pt.to_array());
                extra.push([u, h, si as f32, 2.0]);
            }
            idx.extend([b0, b0 + 1, b0 + 2, b0 + 1, b0 + 3, b0 + 2]);
        }

        let cr = petal_len * 0.30;
        let c_top = head + Vec3::Y * (cr * 0.92);
        let b0 = pos.len() as u32;
        pos.push(c_top.to_array());
        extra.push([0.0, h, si as f32, 3.0]);
        for s in 0..3 {
            let a = tilt_ang + s as f32 * (TAU / 3.0);
            let rim = head + Vec3::new(a.cos() * cr, cr * 0.20, a.sin() * cr);
            pos.push(rim.to_array());
            extra.push([0.0, h, si as f32, 3.0]);
        }
        for s in 0..3u32 {
            idx.extend([b0, b0 + 1 + s, b0 + 1 + ((s + 1) % 3)]);
        }
    }
    finish_mesh(pos, extra, idx)
}

/// Species 7: Low Ground-Hugging Meadow Blooms (Lawn Daisies, Clover Flowers, Buttercups & Speedwell).
/// 2 short stems + 2 low 4-petal miniature blossom cups with domed centers (26 tris).
fn build_ground_bloom_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut extra = Vec::new();
    let mut idx = Vec::new();

    for (si, (ox, oz, h, tilt_ang)) in [
        (0.0f32, 0.0f32, 1.0f32, 0.5f32),
        (0.24, 0.14, 0.74, 3.1),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = Vec3::new(tilt_ang.cos(), 0.0, tilt_ang.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let root = Vec3::new(ox, -0.04, oz);
        let head = root + Vec3::Y * (h + 0.04) + dir * (0.16 * h);

        let stem = [(root, side * 0.022, 0.0), (head, side * 0.014, h)];
        push_strip(&mut pos, &mut extra, &mut idx, &stem, 0.0);

        let petal_len = 0.21 * (0.82 + 0.22 * h);
        let petal_w = 0.088 * (0.82 + 0.22 * h);
        for p in 0..4 {
            let pa = tilt_ang + p as f32 * (TAU / 4.0);
            let pd = Vec3::new(pa.cos(), 0.0, pa.sin());
            let ps = Vec3::new(-pd.z, 0.0, pd.x);
            let p_mid = head + pd * (petal_len * 0.54) + Vec3::Y * (petal_len * 0.18);
            let p_tip = head + pd * petal_len + Vec3::Y * (petal_len * 0.06);
            let b0 = pos.len() as u32;
            for (pt, u) in [
                (head, 0.0),
                (p_mid - ps * petal_w, -1.0),
                (p_mid + ps * petal_w, 1.0),
                (p_tip, 0.0),
            ] {
                pos.push(pt.to_array());
                extra.push([u, h, si as f32, 2.0]);
            }
            idx.extend([b0, b0 + 1, b0 + 2, b0 + 1, b0 + 3, b0 + 2]);
        }

        let cr = petal_len * 0.34;
        let c_top = head + Vec3::Y * (cr * 0.90);
        let b0 = pos.len() as u32;
        pos.push(c_top.to_array());
        extra.push([0.0, h, si as f32, 3.0]);
        for s in 0..3 {
            let a = tilt_ang + s as f32 * (TAU / 3.0);
            let rim = head + Vec3::new(a.cos() * cr, cr * 0.22, a.sin() * cr);
            pos.push(rim.to_array());
            extra.push([0.0, h, si as f32, 3.0]);
        }
        for s in 0..3u32 {
            idx.extend([b0, b0 + 1 + s, b0 + 1 + ((s + 1) % 3)]);
        }
    }
    finish_mesh(pos, extra, idx)
}

/// Species 5: Riverside Tall Reeds, Sedges & Sculpted 3D Velvet Brown Cattails (unit height ~1.0).
/// - 4 sleek 5-segment arched companion reed blades (`part_id = 0`, 36 tris) evaluated along
///   per-strand Cubic Bezier arcs in the vertex shader
/// - 4-sided thin cylindrical stalk (`part_id = 1`, 24 tris) + protruding dry tip spike (`part_id = 2`, 16 tris)
/// - 6-sided sculpted rounded velvet brown cattail cylinder (`part_id = 3`, 60 tris) with outward
///   CCW winding and smooth radial + hemispherical cap normals (`extra.x = ny`, `extra.z = head_v`).
fn build_reed_cattail_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut extra = Vec::new();
    let mut idx = Vec::new();

    // 1. 4 sleek 5-segment companion reed/sedge blades (part_id = 0.0).
    for strand_i in 0..4usize {
        let strand_id = strand_i as f32;
        let segments = 5usize;
        let base = pos.len() as u32;
        for s in 0..segments {
            let u = s as f32 / segments as f32;
            let t = u * (0.86 + 0.14 * u);
            pos.push([-1.0, t, strand_id]);
            extra.push([-1.0, t, strand_id, 0.0]);
            pos.push([1.0, t, strand_id]);
            extra.push([1.0, t, strand_id, 0.0]);
        }
        pos.push([0.0, 1.0, strand_id]);
        extra.push([0.0, 1.0, strand_id, 0.0]);
        for s in 0..segments - 1 {
            let a = base + (s * 2) as u32;
            idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
        let l = base + ((segments - 1) * 2) as u32;
        let tip = base + (segments * 2) as u32;
        idx.extend([l, l + 1, tip]);
    }

    // Helper: append an outward CCW tapered 3D cylinder with smooth radial + vertical normals.
    let push_cylinder = |pos: &mut Vec<[f32; 3]>,
                         extra: &mut Vec<[f32; 4]>,
                         idx: &mut Vec<u32>,
                         sides: usize,
                         rings: &[(f32, f32, f32, f32)],
                         part_id: f32| {
        let base = pos.len() as u32;
        for &(ry, rad, ny, v_param) in rings {
            for s in 0..sides {
                let a = s as f32 * (TAU / sides as f32);
                pos.push([a.cos() * rad, ry, a.sin() * rad]);
                extra.push([ny, ry.clamp(0.0, 1.0), v_param, part_id]);
            }
        }
        for r in 0..rings.len() - 1 {
            let row0 = base + (r * sides) as u32;
            let row1 = row0 + sides as u32;
            for s in 0..sides as u32 {
                let sn = (s + 1) % sides as u32;
                // Outward CCW winding so front faces point radially outward.
                idx.extend([row0 + s, row1 + s, row0 + sn, row0 + sn, row1 + s, row1 + sn]);
            }
        }
    };

    // 2. Thin 4-sided cylindrical cattail stem from base up into the velvet head (part_id = 1.0).
    let stem_rings = [
        (0.000f32, 0.0052f32, 0.0f32, 0.00f32),
        (0.250, 0.0046, 0.0, 0.34),
        (0.500, 0.0040, 0.0, 0.68),
        (0.746, 0.0034, 0.0, 1.00),
    ];
    push_cylinder(&mut pos, &mut extra, &mut idx, 4, &stem_rings, 1.0);

    // 3. Protruding slender dry tip spike above the cattail head (part_id = 2.0).
    let spike_rings = [
        (0.896f32, 0.0030f32, 0.04f32, 0.00f32),
        (0.956, 0.0020, 0.12, 0.50),
        (1.020, 0.0006, 0.78, 1.00),
    ];
    push_cylinder(&mut pos, &mut extra, &mut idx, 4, &spike_rings, 2.0);

    // 4. Sculpted 6-sided rounded velvet brown cattail cylinder head (part_id = 3.0).
    let head_rings = [
        (0.740f32, 0.0036f32, -0.86f32, 0.00f32), // bottom collar tucked onto stem
        (0.752, 0.0138, -0.54, 0.07),             // lower rounded cap shoulder
        (0.778, 0.0172, -0.10, 0.23),             // lower cylindrical velvet body
        (0.862, 0.0166, 0.10, 0.75),              // upper cylindrical velvet body
        (0.888, 0.0128, 0.56, 0.91),              // upper rounded cap shoulder
        (0.902, 0.0032, 0.88, 1.00),              // top collar meeting tip spike
    ];
    push_cylinder(&mut pos, &mut extra, &mut idx, 6, &head_rings, 3.0);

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
                    prepare_visible_cells.in_set(RenderSystems::PrepareResources),
                    prepare_grass_bind_groups.in_set(RenderSystems::PrepareBindGroups),
                    queue_grass.in_set(RenderSystems::Queue),
                ),
            );
    }
}

#[derive(Resource)]
struct DownsGrassPipeline {
    shader: Handle<Shader>,
    flora_shader: Handle<Shader>,
    mesh_pipeline: MeshPipeline,
    grass_layout: BindGroupLayout,
    sampler: Sampler,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct GrassPipelineKey {
    mesh_key: MeshPipelineKey,
    shader_kind: u8, // 0 = downs_grass.wgsl, 1 = downs_flora.wgsl::vs_undergrass, 2 = downs_flora.wgsl::vs_flora
}

fn shader_kind_for_mode(mode: f32) -> u8 {
    if mode > 5.5 && mode < 6.5 {
        1
    } else if (mode > 1.5 && mode < 2.5) || (mode > 3.5 && mode < 4.5) || mode > 6.5 {
        2
    } else {
        0
    }
}

impl FromWorld for DownsGrassPipeline {
    fn from_world(world: &mut World) -> Self {
        let render_device = world.resource::<RenderDevice>();
        let mesh_pipeline = world.resource::<MeshPipeline>().clone();
        let asset_server = world.resource::<AssetServer>();
        let shader = asset_server.load("downs_grass.wgsl");
        let flora_shader = asset_server.load("downs_flora.wgsl");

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
            flora_shader,
            mesh_pipeline,
            grass_layout,
            sampler,
        }
    }
}

impl SpecializedMeshPipeline for DownsGrassPipeline {
    type Key = GrassPipelineKey;

    fn specialize(
        &self,
        key: Self::Key,
        layout: &MeshVertexBufferLayoutRef,
    ) -> Result<RenderPipelineDescriptor, SpecializedMeshPipelineError> {
        let mut desc = self.mesh_pipeline.specialize(key.mesh_key, layout)?;
        desc.label = Some(match key.shader_kind {
            1 => "downs_undergrass_instanced_pipeline".into(),
            2 => "downs_flora_instanced_pipeline".into(),
            _ => "downs_grass_instanced_pipeline".into(),
        });
        desc.layout.push(self.grass_layout.clone());
        let shader = if key.shader_kind == 0 {
            self.shader.clone()
        } else {
            self.flora_shader.clone()
        };
        desc.vertex.shader = shader.clone();
        desc.vertex.entry_point = Some(match key.shader_kind {
            1 => "vs_undergrass".into(),
            2 => "vs_flora".into(),
            _ => "vertex".into(),
        });
        desc.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(1),
        ])?];
        desc.vertex.buffers.push(VertexBufferLayout {
            array_stride: 8,
            step_mode: VertexStepMode::Instance,
            attributes: vec![VertexAttribute {
                shader_location: 2,
                format: VertexFormat::Float32x2,
                offset: 0,
            }],
        });
        if let Some(frag) = desc.fragment.as_mut() {
            frag.shader = shader;
        }
        // Opaque blade triangles use geometric sample coverage. MeshPipeline
        // inherits the sample count from the view key, including for flora.
        debug_assert_eq!(desc.multisample.count, key.mesh_key.msaa_samples());
        desc.primitive.cull_mode = None;
        Ok(desc)
    }
}

// Compact whole cells before submitting the tuft mesh. Each ring still takes one
// draw. Upload stable world roots so culling and shaders use the same scatter.
#[derive(Component)]
struct VisibleCells {
    buffer: Buffer,
    ranges: Vec<(Entity, std::ops::Range<u32>)>,
    eye: Vec3,
    forward: Vec3,
    projection: Vec2,
    ring_sig: u64,
}

// Full-cell jitter cancels the lattice frequencies. A second, independent
// offset lets plants cross cell edges. Integer mixing avoids the ten-cell
// repeats of fract(integer_position * vec2(127.1, 311.7)).
const EXTRA_JITTER: f32 = 0.60;

fn scatter_root(cell: IVec2, spacing: f32, mode: f32) -> Vec2 {
    fn pair(mut n: u32) -> Vec2 {
        n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
        n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
        n ^= n >> 16;
        Vec2::new((n & 0xffff) as f32, (n >> 16) as f32) / 65536.0
    }
    let seed = (cell.x as u32)
        .wrapping_mul(0x9e3779b9)
        .wrapping_add((cell.y as u32).wrapping_mul(0x85ebca6b))
        ^ spacing.to_bits()
        ^ (mode as u32).wrapping_mul(0xc2b2ae35);
    let jitter = pair(seed) + (pair(seed ^ 0x632be59b) - 0.5) * EXTRA_JITTER;
    (cell.as_vec2() + jitter) * spacing
}

#[cfg(test)]
fn collect_cells(bytes: &mut Vec<u8>, eye: Vec3, forward: Vec3, proj: Vec2, ring: Vec4, style: Vec4) {
    collect_cells_with_density(bytes, eye, forward, proj, ring, style, 1.0);
}

fn collect_cells_with_density(
    bytes: &mut Vec<u8>,
    eye: Vec3,
    forward: Vec3,
    proj: Vec2,
    ring: Vec4,
    style: Vec4,
    density_keep: f32,
) {
    let [side, spacing, inner, outer] = ring.to_array();
    let mode = style.z;
    let fade_span = style.w;
    let dir = (forward.xz() + Vec2::new(1e-5, 0.)).normalize_or_zero();
    let centered = inner < 0.5 && (mode < 0.5 || (mode > 5.5 && mode < 7.5));
    let shifted = if centered { 0. } else { outer * 0.42 };
    let origin = ((eye.xz() + dir * shifted) / spacing).floor() - side * 0.5;

    // Only cull cells entirely outside the WGSL distance and view tests.
    // Bound the expanded square plus the bouquet shift before the shader's
    // radius test. Fescue applies its smaller clump pull after that test.
    let bouquet = mode == 4. || mode == 7.;
    let pull = if bouquet { 0.72 } else { 0. };
    let pad = spacing * (0.5 * (1. + EXTRA_JITTER) + pull) * std::f32::consts::SQRT_2 + 0.01;
    let max2 = (outer + pad).powi(2);
    let min2 = (inner - pad).max(0.).powi(2);
    let safe2 = (4.2 + 3.8 * (-forward.y).max(0.) + pad).powi(2);
    let half_cos = proj.x / proj.x.hypot(1.);
    let limit = (half_cos - 0.13).lerp(-0.25, super::smoothstep(0.1, 0.78, forward.y.abs()));
    // Steep downward views see a small patch. Bound the bottom of the valley
    // at -4 m, allowing for the clump shift, bending, and displaced tips.
    let downward = -forward.y;
    let horiz = forward.xz().length();
    let slope = downward * proj.y - horiz;
    let max2 = if slope > 0. {
        let vz_max = (eye.y + 4.).max(0.) * proj.y / slope;
        let reach = vz_max * (horiz + downward / proj.y).hypot(1. / proj.x) + 4.;
        (outer.min(reach) + pad).powi(2)
    } else {
        max2
    };
    let is_undergrass = mode > 5.5 && mode < 6.5;
    let fade_in = if mode < 0.5 { 4.8 } else { 13.0 };
    let thin_outer = mode < 0.5 || is_undergrass;
    let is_flora = (mode > 1.5 && mode < 2.5) || (mode > 3.5 && mode < 4.5) || mode > 6.5;

    for z in 0..side as i32 {
        let row = origin.y + z as f32;
        let dz = (row + 0.5) * spacing - eye.z;
        // Bound each row by the padded visibility circle before scattering.
        let span2 = max2 - dz * dz;
        if span2 < 0. { continue; }
        let span = span2.sqrt() / spacing;
        let center = eye.x / spacing - origin.x - 0.5;
        let first = ((center-span).floor() as i32).max(0);
        let last = ((center+span).ceil() as i32 + 1).min(side as i32);
        for x in first..last {
            let col = origin.x + x as f32;
            let delta = Vec2::new((col + 0.5) * spacing - eye.x, dz);
            let d2 = delta.length_squared();
            if d2 < min2 || d2 > max2 {
                continue;
            }
            let front = delta.dot(dir);
            if d2 > safe2 && front < d2.sqrt() * limit - 1.2 - 2. * pad {
                continue;
            }
            let wxz = scatter_root(IVec2::new(col as i32, row as i32), spacing, mode);
            if density_keep < 0.999 {
                let q_dither =
                    super::hash21(wxz + Vec2::new(17.3 + mode * 11.7, 53.9));
                if q_dither > density_keep {
                    continue;
                }
            }
            // Dither once per root, before submitting all its blade vertices.
            // Keep full height through the overlaps. Only the distant ring
            // and accent plants physically shorten at their outer limits.
            let dist = wxz.distance(eye.xz());
            let entering = inner > 0. && dist < inner + fade_in;
            let leaving = (thin_outer || is_flora) && dist > outer - fade_span;
            if entering || leaving {
                let keep = if entering {
                    super::smoothstep(inner, inner + fade_in, dist)
                } else {
                    1. - super::smoothstep(outer - fade_span, outer, dist)
                };
                if super::hash21(wxz + Vec2::new(31.7, 73.1)) >= keep {
                    continue;
                }
            }
            if is_flora {
                let r3 = super::hash21(wxz + Vec2::new(91.7 + mode * 13.0, 23.4));
                // Natural ~6 m ecological clustering patches (zero uniform confetti!)
                let patch = 0.5 + 0.5 * super::snoise(wxz * 0.14 + Vec2::new(mode * 5.1, -mode * 3.7));
                let sub = 0.5 + 0.5 * super::snoise(wxz * 0.36 + Vec2::new(-7.3, 11.2));
                let cluster = 0.68 * patch + 0.32 * sub;
                let (thresh, max_keep) = if mode < 3.0 {
                    (0.43f32, 0.70f32) // Clover & compact ground rosettes
                } else if mode < 5.0 {
                    (0.48, 0.64) // Ecological wildflower drifts
                } else if mode < 7.5 {
                    (0.46, 0.66) // Close ground-hugging meadow blooms
                } else {
                    (0.42, 0.66) // Damp-ground sedge & sorrel tufts (also gated by moisture in WGSL)
                };
                if cluster < thresh || r3 > (0.30 + max_keep * super::smoothstep(thresh, 0.76, cluster)) {
                    continue;
                }
            }
            bytes.extend_from_slice(&wxz.x.to_le_bytes());
            bytes.extend_from_slice(&wxz.y.to_le_bytes());
        }
    }
}

fn ring_signature(rings: &Query<(Entity, &GrassRing)>) -> u64 {
    let mut sig = 0x9e37_79b9_7f4a_7c15u64;
    for (_, ring) in rings {
        for v in ring.uniforms.ring.to_array() {
            sig = sig.rotate_left(7) ^ (v.to_bits() as u64);
        }
        sig = sig.rotate_left(5) ^ (ring.uniforms.style.w.to_bits() as u64);
        sig = sig.rotate_left(9) ^ (ring.density_keep.to_bits() as u64);
    }
    sig
}

fn prepare_visible_cells(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    views: Query<(Entity, &ExtractedView, Option<&VisibleCells>), With<Camera3d>>,
    rings: Query<(Entity, &GrassRing)>,
    mut scratch: Local<Vec<u8>>,
) {
    let sig = ring_signature(&rings);
    for (entity, view, previous) in &views {
        let eye = view.world_from_view.translation();
        let forward = -view.world_from_view.to_matrix().z_axis.truncate();
        let projection = Vec2::new(view.clip_from_view.x_axis.x, view.clip_from_view.y_axis.y);
        // Stationary views keep the same GPU buffer unless quality/ring parameters change.
        if previous.is_some_and(|old| {
            old.eye == eye
                && old.forward == forward
                && old.projection == projection
                && old.ring_sig == sig
                && old.ranges.len() == rings.iter().len()
                && old.ranges.iter().all(|(id, _)| rings.contains(*id))
        }) {
            continue;
        }
        scratch.clear();
        let mut ranges = Vec::new();
        for (id, ring) in &rings {
            let start = scratch.len() as u32 / 8;
            collect_cells_with_density(
                &mut scratch,
                eye,
                forward,
                projection,
                ring.uniforms.ring,
                ring.uniforms.style,
                ring.density_keep,
            );
            ranges.push((id, start..scratch.len() as u32 / 8));
        }
        let size = scratch.len().max(8) as u64;
        let buffer = match previous {
            Some(old) if old.buffer.size() >= size => old.buffer.clone(),
            _ => device.create_buffer(&BufferDescriptor {
                label: Some("Downs visible grass cells"),
                size: size.next_power_of_two(),
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        };
        if !scratch.is_empty() {
            queue.write_buffer(&buffer, 0, &scratch);
        }
        commands.entity(entity).insert(VisibleCells {
            buffer,
            ranges,
            eye,
            forward,
            projection,
            ring_sig: sig,
        });
    }
}

#[derive(Component)]
struct GrassPrepared {
    _uniform_buffer: Buffer,
    bind_group: BindGroup,
    shader_kind: u8,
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
            shader_kind: shader_kind_for_mode(ring.uniforms.style.z),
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
    type ViewQuery = Read<VisibleCells>;
    type ItemQuery = ();

    #[inline]
    fn render<'w>(
        item: &P,
        visible: &'w VisibleCells,
        _ring: Option<()>,
        (meshes, render_mesh_instances, mesh_allocator): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let Some((_, instances)) = visible.ranges.iter().find(|(id, _)| *id == item.entity())
        else {
            return RenderCommandResult::Skip;
        };
        if instances.is_empty() {
            return RenderCommandResult::Skip;
        }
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
        pass.set_vertex_buffer(1, visible.buffer.slice(..));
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
                    instances.clone(),
                );
            }
            RenderMeshBufferInfo::NonIndexed => {
                pass.draw(vslice.range.clone(), instances.clone());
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
    rings: Query<(Entity, &MainEntity, &GrassPrepared), With<GrassRing>>,
    mut opaque_render_phases: ResMut<ViewBinnedRenderPhases<Opaque3d>>,
    views: Query<&ExtractedView>,
    view_keys: Res<ViewKeyCache>,
) {
    let draw_function = opaque_draw_functions.read().id::<DrawDownsGrass>();
    for view in &views {
        let Some(opaque_phase) = opaque_render_phases.get_mut(&view.retained_view_entity) else {
            continue;
        };
        // Match Bevy's view bind group, including TAA's depth and motion textures.
        let Some(&view_key) = view_keys.get(&view.retained_view_entity) else {
            continue;
        };

        for (render_entity, main_entity, prepared) in &rings {
            let Some(mesh_instance) = render_mesh_instances.render_mesh_queue_data(*main_entity)
            else {
                continue;
            };
            let Some(mesh) = meshes.get(mesh_instance.mesh_asset_id) else {
                continue;
            };
            let key = GrassPipelineKey {
                mesh_key: view_key | MeshPipelineKey::from_primitive_topology(mesh.primitive_topology()),
                shader_kind: prepared.shader_kind,
            };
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
    preset: super::quality::QualityPreset,
) {
    let close_fescue = meshes.add(build_fescue_close_mesh());
    let near_fescue = meshes.add(build_fescue_near_mesh());
    let mid_fescue = meshes.add(build_fescue_mid_mesh());
    let undergrass_mesh = meshes.add(build_undergrass_mesh());
    let herb_mesh = meshes.add(build_herb_rosette_mesh());
    let oat_mesh = meshes.add(build_oat_panicle_mesh());
    let flower_mesh = meshes.add(build_flower_cluster_mesh());
    let ground_bloom_mesh = meshes.add(build_ground_bloom_mesh());
    let sedge_mesh = meshes.add(build_sedge_tuft_mesh());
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

    // Multi-layered meadow carpet:
    //   - Close, near and mid fescue use separate root distributions and overlap at their edges.
    //   - Short Under-Grass Carpet (mode 6, 0-9 m, 360 deg centered): dense 0.08-0.22 m splayed shoots
    //     filling bare-soil gaps underneath & between tall tufts with stochastic dithered handoff.
    //   - Ecological flora layers: clover mats & broadleaf ground rosettes (mode 2), golden oats & sorrel (mode 3),
    //     multi-species wildflower drifts (mode 4), close ground-hugging blooms (mode 7), damp sedge tufts (mode 8),
    //     and riverside reeds/cattails (mode 5).
    let budget = preset.grass_budget();
    for (name, mesh, grid_side, spacing, min_r, max_r, width_mul, height_mul, mode, fade_span) in [
        ("Fescue Close Carpet", close_fescue, 120u32, 0.195f32, 0.0f32, 11.5f32, 1.0f32, 1.05f32, 0.0f32, 4.8f32),
        ("Fescue Near Ring", near_fescue, 154u32, 0.33f32, 6.8f32, 36.0f32, 1.38f32, 1.07f32, 0.0f32, 10.0f32),
        ("Fescue Mid Carpet", mid_fescue, 144u32, 1.18f32, 22.0f32, 124.0f32, 2.25f32, 1.06f32, 1.0f32, 32.0f32),
        ("Short Under-Grass Carpet", undergrass_mesh, 114u32, 0.165f32, 0.0f32, 9.0f32, 1.0f32, 1.0f32, 6.0f32, 3.4f32),
        ("Clover & Broadleaf Rosettes", herb_mesh, 66u32, 0.48f32, 0.0f32, 18.0f32, 1.0f32, 1.0f32, 2.0f32, 5.5f32),
        ("Golden Oat & Sorrel Plumes", oat_mesh, 86u32, 0.78f32, 0.0f32, 48.0f32, 1.0f32, 1.08f32, 3.0f32, 14.0f32),
        ("Wildflower Drifts", flower_mesh, 82u32, 0.68f32, 0.0f32, 34.0f32, 1.0f32, 1.04f32, 4.0f32, 9.0f32),
        ("Ground Meadow Blooms", ground_bloom_mesh, 48u32, 0.56f32, 0.0f32, 12.5f32, 1.0f32, 1.0f32, 7.0f32, 4.0f32),
        ("Damp Sedge & Sorrel Tufts", sedge_mesh, 60u32, 0.78f32, 0.0f32, 28.0f32, 1.0f32, 1.0f32, 8.0f32, 8.0f32),
        ("Riverside Reeds & Cattails", reed_mesh, 74u32, 1.42f32, 0.0f32, 72.0f32, 1.0f32, 1.06f32, 5.0f32, 14.0f32),
    ] {
        let base_ring = Vec4::new(grid_side as f32, spacing, min_r, max_r);
        let base_style = Vec4::new(width_mul, height_mul, mode, fade_span);
        let (ring_v, style_v, density_keep) = scaled_ring_params(base_ring, base_style, budget);
        let mut uniforms = base_uniforms;
        uniforms.ring = ring_v;
        uniforms.style = style_v;
        commands.spawn((
            Name::new(name),
            Mesh3d(mesh),
            Transform::IDENTITY,
            NoFrustumCulling,
            GrassRing {
                uniforms,
                base_ring,
                base_style,
                density_keep,
                wind_tex: wind_tex.clone(),
                clouds_tex: clouds_tex.clone(),
                terrain_tex: terrain_tex.clone(),
                clump_tex: clump_tex.clone(),
                woods: default(),
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn visible(eye: Vec3, forward: Vec3, ring: Vec4, mode: f32) -> HashSet<[u32; 2]> {
        let mut bytes = Vec::new();
        collect_cells(
            &mut bytes,
            eye,
            forward,
            Vec2::new(1.04, 1.66),
            ring,
            Vec4::new(1.0, 1.0, mode, 3.4),
        );
        bytes
            .chunks_exact(8)
            .map(|v| {
                [
                    u32::from_le_bytes(v[..4].try_into().unwrap()),
                    u32::from_le_bytes(v[4..].try_into().unwrap()),
                ]
            })
            .collect()
    }

    #[test]
    fn scatter_breaks_rows_and_diagonals() {
        for (spacing, mode) in [(0.195, 0.), (0.33, 0.), (1.18, 1.), (0.165, 6.)] {
            let mut peaks = [Vec2::ZERO; 4];
            let mut crossings = 0;
            for z in -64..64 {
                for x in -64..64 {
                    let cell = IVec2::new(x, z);
                    let p = scatter_root(cell, spacing, mode) / spacing;
                    crossings += usize::from(p.floor().as_ivec2() != cell);
                    for (sum, phase) in peaks.iter_mut().zip([p.x, p.y, p.x + p.y, p.x - p.y]) {
                        *sum += Vec2::from_angle(phase * TAU);
                    }
                }
            }
            assert!(crossings > 2000);
            assert!(peaks.iter().all(|p| p.length() / 16384. < 0.03));
        }
    }

    #[test]
    fn compacted_cells_keep_jittered_roots_in_view() {
        let eye = Vec3::new(-58.1, 4.0, 42.32);
        let ring = Vec4::new(154., 0.33, 6.8, 36.);
        for forward in [Vec3::NEG_Z, Vec3::new(0.6, 0., -0.8), Vec3::X] {
            let kept = visible(eye, forward, ring, 0.);
            assert!(kept.len() < 154 * 154 * 3 / 4);
            let dir = (forward.xz() + Vec2::new(1e-5, 0.)).normalize();
            let start = ((eye.xz() + dir * (ring.w * 0.42)) / ring.y)
                .floor()
                .as_ivec2()
                - IVec2::splat(77);
            let limit = 1.04f32 / 1.04f32.hypot(1.) - 0.13;
            for row in 0..154 {
                for col in 0..154 {
                    let cell = start + IVec2::new(col, row);
                    let root = scatter_root(cell, ring.y, 0.);
                    let d = root - eye.xz();
                    let r = d.length();
                    let keep = super::super::smoothstep(ring.z, ring.z + 4.8, r)
                        * (1. - super::super::smoothstep(ring.w - 3.4, ring.w, r));
                    if super::super::hash21(root + Vec2::new(31.7, 73.1)) < keep
                        && d.dot(dir) >= r * limit - 1.2
                    {
                        assert!(kept.contains(&root.to_array().map(f32::to_bits)), "lost root at {cell:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn looking_down_keeps_carpet_and_rejects_far_tufts() {
        let eye = Vec3::new(-12.4, 2.8, -5.5);
        let forward = Vec3::new(0., -0.99, -0.141).normalize();
        let carpet = visible(eye, forward, Vec4::new(120., 0.195, 0., 11.5), 0.);
        let center = (eye.xz() / 0.195).floor().as_ivec2();
        for x in -10..=10 {
            for z in -10..=10 {
                let root = scatter_root(center + IVec2::new(x, z), 0.195, 0.);
                assert!(carpet.contains(&root.to_array().map(f32::to_bits)));
            }
        }
        let far = visible(eye, forward, Vec4::new(144., 1.18, 22., 124.), 1.);
        assert!(far.len() < 144 * 144 / 10);
    }

    #[test]
    fn undergrass_carpet_stays_centered_in_lookdown() {
        let eye = Vec3::new(-54.0, 3.2, 38.0);
        let forward = Vec3::new(0., -0.99, -0.141).normalize();
        let under = visible(eye, forward, Vec4::new(114., 0.165, 0., 9.0), 6.);
        let center = (eye.xz() / 0.165).floor().as_ivec2();
        for x in -10..=10 {
            for z in -10..=10 {
                let root = scatter_root(center + IVec2::new(x, z), 0.165, 6.);
                assert!(under.contains(&root.to_array().map(f32::to_bits)));
            }
        }
        assert!(under.len() < 114 * 114 * 3 / 4);
        let horiz = visible(eye, Vec3::NEG_Z, Vec4::new(114., 0.165, 0., 9.0), 6.);
        assert!(horiz.len() < 114 * 114 / 2);
    }

    #[test]
    fn quality_scaling_preserves_fescue_overlap_and_reduces_cells() {
        use super::super::quality::QualityPreset;

        let close_base = (Vec4::new(102., 0.225, 0., 11.5), Vec4::new(1.0, 1.05, 0., 4.8));
        let near_base = (Vec4::new(134., 0.37, 6.8, 36.0), Vec4::new(1.38, 1.07, 0., 10.0));
        let mid_base = (Vec4::new(144., 1.18, 22.0, 124.0), Vec4::new(2.25, 1.06, 1., 32.0));

        // High preset matches original rings verbatim.
        let (cr_hi, cs_hi, cd_hi) =
            scaled_ring_params(close_base.0, close_base.1, QualityPreset::High.grass_budget());
        assert_eq!(cr_hi, close_base.0);
        assert_eq!(cs_hi, close_base.1);
        assert_eq!(cd_hi, 1.0);

        let eye = Vec3::new(-58.0, 12.0, 42.0);
        let forward = Vec3::new(0.6, -0.1, -0.8).normalize();
        let proj = Vec2::new(1.04, 1.66);

        let mut counts = Vec::new();
        for preset in [
            QualityPreset::High,
            QualityPreset::Balanced,
            QualityPreset::Performance,
        ] {
            let budget = preset.grass_budget();
            let (cr, cs, cd) = scaled_ring_params(close_base.0, close_base.1, budget);
            let (nr, ns, nd) = scaled_ring_params(near_base.0, near_base.1, budget);
            let (mr, ms, md) = scaled_ring_params(mid_base.0, mid_base.1, budget);

            // Close -> Near overlap: Near min_r must be strictly inside Close's fade-out band (no gap/fold ring).
            assert!(nr.z < cr.w - 3.5 && nr.z + 4.8 >= cr.w);
            // Near -> Mid overlap: Mid min_r must be strictly inside Near's fade-out band.
            assert!(mr.z < nr.w - ns.w * 0.5 && mr.z + 13.0 >= nr.w - 2.0);

            let mut bytes = Vec::new();
            collect_cells_with_density(&mut bytes, eye, forward, proj, cr, cs, cd);
            collect_cells_with_density(&mut bytes, eye, forward, proj, nr, ns, nd);
            collect_cells_with_density(&mut bytes, eye, forward, proj, mr, ms, md);
            counts.push(bytes.len() / 8);
        }

        assert!(
            counts[0] > counts[1] && counts[1] > counts[2],
            "expected strictly decreasing cell budget across High/Balanced/Perf, got {counts:?}"
        );
    }

    #[test]
    fn reed_cattail_mesh_has_sculpted_6_sided_head_stem_spike_and_arched_blades() {
        use bevy::mesh::VertexAttributeValues;

        let mesh = build_reed_cattail_mesh();
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing position attribute");
        };
        let Some(VertexAttributeValues::Float32x4(extra)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("missing extra attribute");
        };
        let Some(Indices::U32(idx)) = mesh.indices() else {
            panic!("missing u32 indices");
        };

        // Lean triangle budget for 1-draw-call instancing.
        let tris = idx.len() / 3;
        assert!(
            (100..=160).contains(&tris),
            "unexpected cattail+reed triangle count: {tris}"
        );

        let blade_verts = extra.iter().filter(|e| e[3] == 0.0).count();
        let stem_verts = extra.iter().filter(|e| e[3] == 1.0).count();
        let spike_verts = extra.iter().filter(|e| e[3] == 2.0).count();
        let head_verts = extra.iter().filter(|e| e[3] == 3.0).count();
        assert_eq!(blade_verts, 4 * 11, "4 five-segment reed blades");
        assert_eq!(stem_verts, 4 * 4, "4-sided cylindrical stem");
        assert_eq!(spike_verts, 3 * 4, "4-sided protruding tip spike");
        assert_eq!(head_verts, 6 * 6, "6-sided 6-ring sculpted cattail cylinder");

        // Verify outward CCW triangle winding on the 6-sided cattail cylinder body.
        for tri in idx.chunks_exact(3) {
            let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            if extra[a][3] == 3.0 && extra[b][3] == 3.0 && extra[c][3] == 3.0 {
                let pa = Vec3::from_array(pos[a]);
                let pb = Vec3::from_array(pos[b]);
                let pc = Vec3::from_array(pos[c]);
                let n = (pb - pa).cross(pc - pa);
                let center_xz = Vec3::new((pa.x + pb.x + pc.x) / 3.0, 0.0, (pa.z + pb.z + pc.z) / 3.0);
                assert!(
                    n.dot(center_xz) > 0.0,
                    "cattail cylinder triangle must face outward CCW"
                );
            }
        }
    }
}
