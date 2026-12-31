//! Southern island coastline:
//! 1. Rolling breaking ocean surf waves with BlueprintBin Jerlov 1C/3C optics (`assets/downs_ocean.wgsl`),
//!    rendered via `AlphaMode::Blend` + camera `NoIndirectDrawing` (crash-free on Adreno Vulkan & DX12)
//!    and completely hidden when inland (`cam.z < 120 m`) for 0.0 ms inland FPS regression.
//! 2. Deterministic clusters of weathered coastal granite boulders/outcrops along the western rocky
//!    headland & tide-pool shelf (plus subtle eastern cove anchor boulders) with dark wet tide-line
//!    staining, shallow tide-pool shimmer, and ocean surf foam collars.
//! 3. Instant exploration presets (`coast_view`, `coast_aerial_view`) and seamless horizon opening.

use std::f32::consts::{PI, TAU};

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use super::{
    DownsCamera, SceneState, coastal_shore_z, load_repeating, sync_materials, terrain_height,
    weather::WeatherState, wind::WindField,
};

/// Inland culling threshold: when camera `z < OCEAN_CULL_Z`, ocean & coastal props are hidden
/// completely so inland overlook/river/meadow views incur 0.0 ms FPS cost.
pub const OCEAN_CULL_Z: f32 = 120.0;

/// Distance south where the narrow inland river surface hands off cleanly to the coastal ocean
/// shader so the two transparent water meshes never double-blend over the bay.
const RIVER_HANDOFF_Z: f32 = 225.0;

const MAX_ROCK_COLLARS: usize = 16;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct DownsOceanMat {
    #[uniform(0)]
    pub lighting: Vec4,
    #[uniform(1)]
    pub sky_state: Vec4,
    #[uniform(2)]
    pub focus: Vec4,
    #[texture(3)]
    #[sampler(4)]
    pub clouds: Handle<Image>,
    #[texture(5)]
    pub sky_radiance: Handle<Image>,
    #[uniform(6)]
    pub weather_info: Vec4,
    #[uniform(7)]
    pub rock_collars: [Vec4; MAX_ROCK_COLLARS],
}

impl Material for DownsOceanMat {
    fn vertex_shader() -> ShaderRef {
        "downs_ocean.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "downs_ocean.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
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
pub struct CoastRockMat {
    #[uniform(0)]
    pub lighting: Vec4,
    #[uniform(1)]
    pub sky_state: Vec4,
    #[uniform(2)]
    pub focus: Vec4,
    #[texture(3)]
    #[sampler(4)]
    pub clouds: Handle<Image>,
    #[texture(5)]
    pub sky_radiance: Handle<Image>,
    #[uniform(6)]
    pub weather_info: Vec4,
    #[texture(7)]
    pub rock_tex: Handle<Image>,
}

impl Material for CoastRockMat {
    fn vertex_shader() -> ShaderRef {
        "downs_ocean.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "downs_ocean.wgsl".into()
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        desc: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        desc.vertex.shader_defs.push("COAST_ROCK".into());
        if let Some(frag) = &mut desc.fragment {
            frag.shader_defs.push("COAST_ROCK".into());
        }
        Ok(())
    }
}

#[derive(Component)]
pub struct OceanMesh;

#[derive(Component)]
pub struct CoastProp;

#[derive(Resource)]
struct CoastState {
    inland_mountain_mesh: Option<Handle<Mesh>>,
    coastal_mountain_mesh: Handle<Mesh>,
    using_coastal_ring: bool,
}

pub struct CoastPlugin;

impl Plugin for CoastPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            MaterialPlugin::<DownsOceanMat> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            },
            MaterialPlugin::<CoastRockMat> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            },
        ))
        .add_systems(Startup, setup_coast.after(super::setup))
        .add_systems(Update, update_coast.after(sync_materials));
    }
}

/// Pure helper deciding whether the coastal ocean & props should be visible for camera `z`.
#[inline]
pub fn ocean_visible_for_z(cam_z: f32) -> bool {
    cam_z >= OCEAN_CULL_Z
}

/// Eye-level beach viewpoint on the western cove edge watching breaking turquoise surf,
/// wet-sand swash reflections, weathered rocky granite boulders, and open ocean horizon.
pub fn coast_view() -> Transform {
    let p = Vec2::new(-38.0, 351.0);
    let y = terrain_height(p).max(0.8) + 1.85;
    let target = Vec3::new(14.0, 0.35, 412.0);
    Transform::from_xyz(p.x, y, p.y).looking_at(target, Vec3::Y)
}

/// High coastal overlook framing the curved golden sandy cove, western granite boulders
/// and tide pools, concentric lacy foam lines, and wild untamed island hills behind.
pub fn coast_aerial_view() -> Transform {
    let p = Vec2::new(72.0, 278.0);
    let y = terrain_height(p).max(4.0) + 56.0;
    let target = Vec3::new(-32.0, 0.0, 392.0);
    Transform::from_xyz(p.x, y, p.y).looking_at(target, Vec3::Y)
}

/// Subdivided `[u in -1..1, v in 0..1]` ocean grid warped in `downs_ocean.wgsl`
/// to concentrate vertex resolution in the breaking surf zone while reaching the 6.6 km horizon.
fn build_ocean_grid(nx: usize, nz: usize) -> Mesh {
    let mut pos = Vec::with_capacity((nx + 1) * (nz + 1));
    let mut idx = Vec::with_capacity(nx * nz * 6);
    for j in 0..=nz {
        let v = j as f32 / nz as f32;
        for i in 0..=nx {
            let u = (i as f32 / nx as f32) * 2.0 - 1.0;
            pos.push([u, 0.0, v]);
        }
    }
    let stride = (nx + 1) as u32;
    for j in 0..nz as u32 {
        for i in 0..nx as u32 {
            let a = j * stride + i;
            let b = a + stride;
            idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_indices(Indices::U32(idx))
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Coastal variant of the radial mountain ring that smoothly tapers down into sea-level
/// east/west headlands and opens the southern ocean sector (`sin(ang) > 0.34`) to the horizon.
fn build_coastal_mountain_ring(ang_segs: usize, rad_rings: usize) -> Mesh {
    let mut pos = Vec::with_capacity((ang_segs + 1) * (rad_rings + 1));
    let mut idx = Vec::with_capacity(ang_segs * rad_rings * 6);
    for r in 0..=rad_rings {
        let rt = r as f32 / rad_rings as f32;
        for a in 0..=ang_segs {
            let ang = a as f32 / ang_segs as f32 * TAU;
            let south = ang.sin();
            let taper = 1.0 - smoothstep(0.04, 0.34, south);
            pos.push([ang, rt * taper, 0.0]);
        }
    }
    let stride = (ang_segs + 1) as u32;
    for r in 0..rad_rings as u32 {
        for a in 0..ang_segs as u32 {
            let ang0 = a as f32 / ang_segs as f32 * TAU;
            let ang1 = (a + 1) as f32 / ang_segs as f32 * TAU;
            if ang0.sin() >= 0.33 && ang1.sin() >= 0.33 {
                continue;
            }
            let i0 = r * stride + a;
            let i1 = i0 + 1;
            let j0 = i0 + stride;
            let j1 = j0 + 1;
            idx.extend([i0, j0, i1, i1, j0, j1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_indices(Indices::U32(idx))
}

/// Sculpted organic weathered coastal granite boulder mesh (non-uniform stratified rock form).
fn build_granite_boulder_mesh(seed: u32, lat_segs: usize, lon_segs: usize) -> Mesh {
    let mut pos = Vec::with_capacity((lat_segs + 1) * (lon_segs + 1));
    let mut uvs = Vec::with_capacity((lat_segs + 1) * (lon_segs + 1));
    let mut idx = Vec::with_capacity(lat_segs * lon_segs * 6);

    let phase_a = (seed as f32) * 1.73 + 0.4;
    let phase_b = (seed as f32) * 2.91 - 1.1;
    let phase_c = (seed as f32) * 4.17 + 2.3;

    for j in 0..=lat_segs {
        let v = j as f32 / lat_segs as f32;
        let theta = v * PI;
        let sin_t = theta.sin();
        let cos_t = theta.cos();
        for i in 0..=lon_segs {
            let u = i as f32 / lon_segs as f32;
            let phi = u * TAU;
            let dir = Vec3::new(sin_t * phi.cos(), cos_t, sin_t * phi.sin());

            // Multi-frequency angular granite facets + flattened coastal wave-worn underside/top
            let f1 = (dir.x * 2.4 + phase_a).sin() * (dir.z * 2.2 - phase_b).cos();
            let f2 = (dir.y * 3.8 + dir.x * 2.1 + phase_c).sin();
            let f3 = ((dir.x * 4.7 - dir.z * 5.1 + phase_b).cos()
                * (dir.y * 4.3 + phase_a).sin())
            .abs();
            let strata = (dir.y * 6.5 + f1 * 1.4).sin() * 0.055;
            let r = (1.0 + 0.19 * f1 + 0.11 * f2 - 0.10 * f3 + strata).clamp(0.68, 1.32);

            let mut p = dir * r;
            // Slightly broader settled base & natural coastal bench top
            if p.y < 0.0 {
                p.y *= 0.72;
            } else {
                p.y *= 0.86;
            }
            pos.push(p.to_array());
            uvs.push([u, v]);
        }
    }

    let stride = (lon_segs + 1) as u32;
    for j in 0..lat_segs as u32 {
        for i in 0..lon_segs as u32 {
            let a = j * stride + i;
            let b = a + stride;
            idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }

    let mut normals = vec![Vec3::ZERO; pos.len()];
    for tri in idx.chunks_exact(3) {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        let p0 = Vec3::from_array(pos[i0]);
        let p1 = Vec3::from_array(pos[i1]);
        let p2 = Vec3::from_array(pos[i2]);
        let n = (p1 - p0).cross(p2 - p0);
        normals[i0] += n;
        normals[i1] += n;
        normals[i2] += n;
    }
    let norm_arr: Vec<[f32; 3]> = normals
        .into_iter()
        .map(|n| n.normalize_or(Vec3::Y).to_array())
        .collect();

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, norm_arr)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(idx))
}

#[derive(Clone, Copy)]
struct CoastalBoulderSpec {
    x: f32,
    dz_offset: f32,
    scale: Vec3,
    yaw: f32,
    pitch: f32,
    variant: usize,
    foam_strength: f32,
}

/// Deterministic weathered coastal granite boulder & headland outcrop clusters.
/// Anchors the western rocky headland & tide-pool shelf plus framing eastern cove outcrops.
fn coastal_boulder_specs() -> &'static [CoastalBoulderSpec] {
    const SPECS: &[CoastalBoulderSpec] = &[
        // Western foreground tide-pool cluster (visible in both --coast and --coast-aerial)
        CoastalBoulderSpec {
            x: -54.0,
            dz_offset: 3.5,
            scale: Vec3::new(4.2, 2.3, 3.6),
            yaw: 0.45,
            pitch: 0.08,
            variant: 0,
            foam_strength: 0.95,
        },
        CoastalBoulderSpec {
            x: -59.5,
            dz_offset: 6.2,
            scale: Vec3::new(2.8, 1.5, 2.5),
            yaw: 1.62,
            pitch: -0.06,
            variant: 1,
            foam_strength: 0.90,
        },
        CoastalBoulderSpec {
            x: -48.5,
            dz_offset: -2.0,
            scale: Vec3::new(2.3, 1.15, 2.0),
            yaw: 2.35,
            pitch: 0.05,
            variant: 2,
            foam_strength: 0.72,
        },
        CoastalBoulderSpec {
            x: -43.0,
            dz_offset: 9.5,
            scale: Vec3::new(2.4, 1.35, 2.2),
            yaw: 0.92,
            pitch: 0.10,
            variant: 1,
            foam_strength: 0.96,
        },
        CoastalBoulderSpec {
            x: -66.0,
            dz_offset: -3.5,
            scale: Vec3::new(5.4, 3.1, 4.3),
            yaw: 1.12,
            pitch: 0.04,
            variant: 0,
            foam_strength: 0.85,
        },
        // Western surf sea-stacks & tide-pool rim outcrops
        CoastalBoulderSpec {
            x: -74.0,
            dz_offset: 11.0,
            scale: Vec3::new(4.8, 2.9, 4.1),
            yaw: 2.80,
            pitch: -0.09,
            variant: 2,
            foam_strength: 1.00,
        },
        CoastalBoulderSpec {
            x: -82.0,
            dz_offset: 4.5,
            scale: Vec3::new(3.9, 2.1, 3.4),
            yaw: 0.25,
            pitch: 0.07,
            variant: 1,
            foam_strength: 0.92,
        },
        CoastalBoulderSpec {
            x: -92.0,
            dz_offset: -4.0,
            scale: Vec3::new(6.8, 3.9, 5.2),
            yaw: 1.95,
            pitch: 0.06,
            variant: 0,
            foam_strength: 0.88,
        },
        CoastalBoulderSpec {
            x: -104.0,
            dz_offset: 8.0,
            scale: Vec3::new(5.6, 3.4, 4.6),
            yaw: 3.45,
            pitch: -0.05,
            variant: 2,
            foam_strength: 0.98,
        },
        CoastalBoulderSpec {
            x: -118.0,
            dz_offset: -2.5,
            scale: Vec3::new(7.4, 4.5, 5.8),
            yaw: 0.78,
            pitch: 0.04,
            variant: 0,
            foam_strength: 0.90,
        },
        // Smaller scattered cobbles / low tide-pool ledge rocks around the western cove
        CoastalBoulderSpec {
            x: -51.5,
            dz_offset: -6.8,
            scale: Vec3::new(1.8, 0.85, 1.5),
            yaw: 1.35,
            pitch: 0.03,
            variant: 2,
            foam_strength: 0.45,
        },
        CoastalBoulderSpec {
            x: -63.0,
            dz_offset: 14.5,
            scale: Vec3::new(3.2, 1.9, 2.8),
            yaw: 2.10,
            pitch: -0.07,
            variant: 1,
            foam_strength: 0.95,
        },
        CoastalBoulderSpec {
            x: -78.5,
            dz_offset: -9.0,
            scale: Vec3::new(4.4, 2.2, 3.5),
            yaw: 0.55,
            pitch: 0.05,
            variant: 0,
            foam_strength: 0.65,
        },
        // Eastern rocky cove framing outcrops (balances the crescent bay composition)
        CoastalBoulderSpec {
            x: 86.0,
            dz_offset: 5.5,
            scale: Vec3::new(4.5, 2.4, 3.7),
            yaw: 2.45,
            pitch: 0.06,
            variant: 0,
            foam_strength: 0.94,
        },
        CoastalBoulderSpec {
            x: 96.0,
            dz_offset: -1.5,
            scale: Vec3::new(5.8, 3.3, 4.6),
            yaw: 1.05,
            pitch: -0.04,
            variant: 2,
            foam_strength: 0.86,
        },
        CoastalBoulderSpec {
            x: 112.0,
            dz_offset: 9.0,
            scale: Vec3::new(6.4, 3.8, 5.1),
            yaw: 0.32,
            pitch: 0.05,
            variant: 1,
            foam_strength: 0.98,
        },
    ];
    SPECS
}

#[allow(clippy::too_many_arguments)]
fn setup_coast(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ocean_mats: ResMut<Assets<DownsOceanMat>>,
    mut rock_mats: ResMut<Assets<CoastRockMat>>,
    state: Res<SceneState>,
    assets: Res<AssetServer>,
    cam: Single<&Transform, With<DownsCamera>>,
    named_meshes: Query<(&Name, &Mesh3d)>,
) {
    let tod = state.time_of_day();
    let initial_lighting = tod.light_dir.extend(tod.day);
    let initial_sky = Vec4::new(0.0, 0.0, 0.48, 1.0);
    let initial_weather = Vec4::new(0.0, 0.0, 0.0, tod.twilight);
    let initial_vis = if ocean_visible_for_z(cam.translation.z) {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    let specs = coastal_boulder_specs();
    let mut rock_collars = [Vec4::ZERO; MAX_ROCK_COLLARS];
    for (idx, s) in specs.iter().take(MAX_ROCK_COLLARS).enumerate() {
        let wz = coastal_shore_z(s.x) + s.dz_offset;
        let rad = 0.5 * (s.scale.x + s.scale.z) * 0.92;
        rock_collars[idx] = Vec4::new(s.x, wz, rad, s.foam_strength);
    }

    // 1. Subdivided coastal ocean grid covering the bay out to the 6.6 km distant sea horizon.
    commands.spawn((
        OceanMesh,
        Name::new("Southern Ocean"),
        Mesh3d(meshes.add(build_ocean_grid(168, 148))),
        MeshMaterial3d(ocean_mats.add(DownsOceanMat {
            lighting: initial_lighting,
            sky_state: initial_sky,
            focus: Vec4::new((cam.translation.x / 4.0).floor() * 4.0, 0.0, cam.translation.z, 0.0),
            clouds: state._clouds.clone(),
            sky_radiance: state.sky_radiance.clone(),
            weather_info: initial_weather,
            rock_collars,
        })),
        initial_vis,
        bevy::camera::visibility::NoFrustumCulling,
        NotShadowCaster,
    ));

    // 2. Deterministic weathered coastal granite boulder & tide-pool outcrop clusters.
    let rock_tex = load_repeating(&assets, "rock_face_03.png");
    let rock_mat = rock_mats.add(CoastRockMat {
        lighting: initial_lighting,
        sky_state: initial_sky,
        focus: Vec4::ZERO,
        clouds: state._clouds.clone(),
        sky_radiance: state.sky_radiance.clone(),
        weather_info: initial_weather,
        rock_tex,
    });
    let variants = [
        meshes.add(build_granite_boulder_mesh(17, 14, 22)),
        meshes.add(build_granite_boulder_mesh(43, 14, 22)),
        meshes.add(build_granite_boulder_mesh(89, 14, 22)),
    ];

    for (i, s) in specs.iter().enumerate() {
        let wz = coastal_shore_z(s.x) + s.dz_offset;
        let ground_y = terrain_height(Vec2::new(s.x, wz));
        // Embed boulder base naturally into sand/rock shelf so zero floating seams appear.
        let y = ground_y + s.scale.y * 0.24;
        commands.spawn((
            CoastProp,
            Name::new(format!("Coastal Boulder {i}")),
            Mesh3d(variants[s.variant % variants.len()].clone()),
            MeshMaterial3d(rock_mat.clone()),
            Transform::from_xyz(s.x, y, wz)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, s.yaw, s.pitch, 0.0))
                .with_scale(s.scale),
            initial_vis,
            NotShadowCaster,
        ));
    }

    // Grab the original 360-degree mountain ring mesh and pre-build the southern-sea-open variant.
    let inland_mountain_mesh = named_meshes
        .iter()
        .find(|(n, _)| n.as_str() == "Highland Mountains")
        .map(|(_, m)| m.0.clone());
    let coastal_mountain_mesh = meshes.add(build_coastal_mountain_ring(256, 56));

    commands.insert_resource(CoastState {
        inland_mountain_mesh,
        coastal_mountain_mesh,
        using_coastal_ring: false,
    });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_coast(
    state: Res<SceneState>,
    wind_field: Res<WindField>,
    weather: Res<WeatherState>,
    cam: Single<&Transform, With<DownsCamera>>,
    mut coast_state: ResMut<CoastState>,
    mut ocean_mats: ResMut<Assets<DownsOceanMat>>,
    mut rock_mats: ResMut<Assets<CoastRockMat>>,
    mut ocean_vis: Query<&mut Visibility, (Or<(With<OceanMesh>, With<CoastProp>)>, Without<Name>)>,
    mut named_entities: Query<
        (&Name, &mut Visibility, Option<&mut Mesh3d>),
        (Without<OceanMesh>, Without<CoastProp>),
    >,
    mut coast_named_vis: Query<&mut Visibility, Or<(With<OceanMesh>, With<CoastProp>)>>,
) {
    let _ = &mut ocean_vis;
    let cam_pos = cam.translation;
    let show_ocean = ocean_visible_for_z(cam_pos.z);
    let target_ocean_vis = if show_ocean {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    for mut vis in &mut coast_named_vis {
        if *vis != target_ocean_vis {
            *vis = target_ocean_vis;
        }
    }

    // Smooth handoff on the coast: hide inland river surface past RIVER_HANDOFF_Z so it never
    // double-blends over the Jerlov ocean waves, and open the southern mountain arc to the horizon.
    let handoff_river = cam_pos.z >= RIVER_HANDOFF_Z;
    let open_sea_horizon = cam_pos.z >= 190.0;
    for (name, mut vis, mesh_opt) in &mut named_entities {
        match name.as_str() {
            "River surface" => {
                let want = if handoff_river {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                if *vis != want {
                    *vis = want;
                }
            }
            "Wide River" => {
                let want = if cam_pos.z >= 275.0 {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                if *vis != want {
                    *vis = want;
                }
            }
            "Highland Mountains" => {
                if let Some(mut mesh3d) = mesh_opt {
                    if open_sea_horizon && !coast_state.using_coastal_ring {
                        mesh3d.0 = coast_state.coastal_mountain_mesh.clone();
                        coast_state.using_coastal_ring = true;
                    } else if !open_sea_horizon && coast_state.using_coastal_ring {
                        if let Some(inland) = &coast_state.inland_mountain_mesh {
                            mesh3d.0 = inland.clone();
                        }
                        coast_state.using_coastal_ring = false;
                    }
                }
            }
            _ => {}
        }
    }

    // Zero CPU/uniform update overhead when completely inland.
    if !show_ocean {
        return;
    }

    let tod = state.time_of_day();
    let day = (tod.day * weather.day_factor()).clamp(0.0, 1.0);
    let lighting = tod.light_dir.extend(day);
    let base_cover = 0.47 + 0.06 * (wind_field.time * 0.025).sin();
    let cover = weather.cloud_cover(base_cover);
    let wind_strength = wind_field.strength * weather.wind_boost();
    let sky_state = Vec4::new(state.drift.x, state.drift.y, cover, wind_strength);
    let weather_info = weather.weather_uniform(tod.twilight);
    let snap_x = (cam_pos.x / 4.0).floor() * 4.0;
    let focus = Vec4::new(snap_x, wind_field.time, cam_pos.z, weather.wetness);

    for (_, m) in ocean_mats.iter_mut() {
        m.lighting = lighting;
        m.sky_state = sky_state;
        m.focus = focus;
        m.weather_info = weather_info;
    }
    for (_, m) in rock_mats.iter_mut() {
        m.lighting = lighting;
        m.sky_state = sky_state;
        m.focus = focus;
        m.weather_info = weather_info;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downs::mountain_height;

    #[test]
    fn inland_terrain_height_is_100_percent_unchanged_for_z_le_280() {
        let samples = [
            Vec2::new(0.0, 0.0),
            Vec2::new(-58.0, 42.0),
            Vec2::new(-94.0, 68.0),
            Vec2::new(-56.1, 31.7),
            Vec2::new(18.0, -52.0),
            Vec2::new(120.0, 280.0),
            Vec2::new(-240.0, 280.0),
            Vec2::new(0.0, 279.99),
            Vec2::new(-450.0, -320.0),
            Vec2::new(680.0, 150.0),
        ];
        for p in samples {
            assert!(p.y <= 280.0);
            assert_eq!(
                terrain_height(p),
                mountain_height(p),
                "inland height changed at {p:?}"
            );
        }
    }

    #[test]
    fn southern_coast_slopes_smoothly_below_sea_level_past_380m() {
        // Across the sandy cove center (x = -35..75 m), z > 380 m is below sea level and slopes down to -12 m.
        for &x in &[-25.0_f32, 0.0, 15.0, 40.0, 65.0] {
            let h_beach = terrain_height(Vec2::new(x, 338.0));
            let h_surf = terrain_height(Vec2::new(x, 385.0));
            let h_mid = terrain_height(Vec2::new(x, 460.0));
            let h_deep = terrain_height(Vec2::new(x, 700.0));
            assert!(
                h_beach > 0.0,
                "expected dry beach above sea level at ({x}, 338), got {h_beach}"
            );
            assert!(
                h_surf < 0.0,
                "expected shoaling surf seabed < 0 at ({x}, 385), got {h_surf}"
            );
            assert!(
                h_mid < h_surf && h_deep <= h_mid,
                "expected monotonic offshore slope at x={x}: {h_surf} -> {h_mid} -> {h_deep}"
            );
            assert!(
                (-12.5..=-11.5).contains(&h_deep),
                "expected ~-12m deep seabed at ({x}, 700), got {h_deep}"
            );
        }

        // Continuity sweep across the z = 280..520 m coastal transition
        let mut prev = terrain_height(Vec2::new(15.0, 280.0));
        for step in 1..=60 {
            let z = 280.0 + step as f32 * 4.0;
            let h = terrain_height(Vec2::new(15.0, z));
            assert!(h.is_finite());
            assert!(
                (h - prev).abs() < 2.0,
                "coastal step jump too large at z={z}: {prev} -> {h}"
            );
            prev = h;
        }
    }

    #[test]
    fn ocean_hides_when_inland_below_120m() {
        assert!(!ocean_visible_for_z(-120.0));
        assert!(!ocean_visible_for_z(0.0));
        assert!(!ocean_visible_for_z(42.0));
        assert!(!ocean_visible_for_z(119.99));
        assert!(ocean_visible_for_z(120.0));
        assert!(ocean_visible_for_z(355.0));
    }
}
