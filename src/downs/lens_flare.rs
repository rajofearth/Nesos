//! Physically grounded optical sun lens glare & flare overlay (1 quad, 1 draw call).
//! Performs lightweight CPU-side raymarching against the unified terrain + mountain heightfield
//! and live `Woods::shade` canopy map, attenuated by weather (`overcast`, `rain_intensity`),
//! time of day (`tod.day`), underwater camera height, and frustum visibility.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{AsBindGroup, CompareFunction, ShaderType},
    shader::ShaderRef,
};

use super::{
    DownsCamera, SceneState, smoothstep, terrain_height, weather::WeatherState, woods::Woods,
};

const SHADE_MAP_SIZE: i32 = 1024;

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct LensFlareUniforms {
    /// xy = sun screen UV [0..1], z = effective intensity [0..1], w = viewport aspect (w/h)
    pub sun_screen: Vec4,
    /// xyz = linear HDR solar tint, w = dusk / golden-hour factor [0..1]
    pub tint_dusk: Vec4,
    /// x = elapsed time, y = on-screen core visibility [0..1], z = sun elevation, w = reserved
    pub motion: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct LensFlareMat {
    #[uniform(0)]
    pub uniforms: LensFlareUniforms,
}

impl Material for LensFlareMat {
    fn vertex_shader() -> ShaderRef {
        "downs_lens_flare.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "downs_lens_flare.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        desc: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        desc.primitive.cull_mode = None;
        if let Some(ds) = desc.depth_stencil.as_mut() {
            ds.depth_write_enabled = false;
            ds.depth_compare = CompareFunction::Always;
        }
        Ok(())
    }
}

#[derive(Component)]
struct LensFlareQuad;

#[derive(Resource, Default)]
struct LensFlareState {
    smoothed_vis: f32,
    last_cam_pos: Vec3,
    initialized: bool,
}

pub struct LensFlarePlugin;

impl Plugin for LensFlarePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LensFlareState>()
            .add_plugins(MaterialPlugin::<LensFlareMat> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            })
            .add_systems(Startup, setup_lens_flare.after(super::setup))
            .add_systems(Update, update_lens_flare.after(super::sync_materials));
    }
}

fn build_fullscreen_quad() -> Mesh {
    let pos = vec![
        [-1.0, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
    ];
    let norm = vec![[0.0, 0.0, 1.0]; 4];
    let uv = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let idx = vec![0u32, 1, 2, 0, 2, 3];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, norm)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(idx))
}

fn setup_lens_flare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<LensFlareMat>>,
) {
    let mat = mats.add(LensFlareMat {
        uniforms: LensFlareUniforms::default(),
    });
    commands.spawn((
        LensFlareQuad,
        Name::new("Optical Sun Lens Flare"),
        Mesh3d(meshes.add(build_fullscreen_quad())),
        MeshMaterial3d(mat),
        Transform::default(),
        NoFrustumCulling,
        NotShadowCaster,
    ));
}

/// Samples the CPU-side `Woods::shade` 1024x1024 RGBA8 canopy map (`G` = height/20m, `B` = cover)
/// along the sun ray from `cam_pos` to compute tree-crown transmittance in `[0, 1]`.
pub fn canopy_sun_transmittance(cam_pos: Vec3, sun_dir: Vec3, shade_rgba: &[u8]) -> f32 {
    let expected = (SHADE_MAP_SIZE * SHADE_MAP_SIZE * 4) as usize;
    if shade_rgba.len() < expected || sun_dir.y <= 0.01 {
        return 1.0;
    }
    const STEPS: [f32; 10] = [1.5, 3.0, 5.0, 7.5, 11.0, 15.0, 20.0, 26.0, 34.0, 44.0];
    let mut transmittance = 1.0f32;
    for &t in &STEPS {
        let p = cam_pos + sun_dir * t;
        let ix = p.x.floor() as i32;
        let iz = p.z.floor() as i32;
        let tx = ix.rem_euclid(SHADE_MAP_SIZE);
        let tz = iz.rem_euclid(SHADE_MAP_SIZE);
        let idx = ((tz * SHADE_MAP_SIZE + tx) * 4) as usize;
        let crown_h = (shade_rgba[idx + 1] as f32 / 255.0) * 20.0;
        let cover = shade_rgba[idx + 2] as f32 / 255.0;
        if cover <= 0.03 || crown_h <= 0.4 {
            continue;
        }
        let ground = terrain_height(p.xz());
        let rel_y = p.y - ground;
        // Trees hold foliage from lower boughs (~1.2 m) up to crown_h; rays above crown_h pass freely.
        if rel_y < crown_h + 0.8 && rel_y > 0.3 {
            let vertical_weight = (1.0 - smoothstep(crown_h * 0.72, crown_h + 0.8, rel_y))
                * smoothstep(0.3, 1.8, rel_y);
            transmittance *= 1.0 - (cover * vertical_weight * 0.86).clamp(0.0, 0.96);
            if transmittance < 0.01 {
                return 0.0;
            }
        }
    }
    transmittance.clamp(0.0, 1.0)
}

/// Raymarches `terrain_height` (unified rolling downs + highland mountains) along `sun_dir`
/// from `cam_pos` out to 5.8 km and returns soft angular solar visibility in `[0, 1]`.
pub fn terrain_sun_visibility(cam_pos: Vec3, sun_dir: Vec3) -> f32 {
    if sun_dir.y <= 0.01 {
        return 0.0;
    }
    // Logarithmic raymarch distances covering near hills (2..120 m), mid ridges (120..800 m),
    // and distant alpine peaks (800..5800 m).
    const STEPS: [f32; 28] = [
        2.5, 5.0, 9.0, 15.0, 24.0, 36.0, 52.0, 74.0, 102.0, 140.0, 190.0, 255.0, 340.0, 445.0,
        575.0, 730.0, 920.0, 1150.0, 1430.0, 1770.0, 2180.0, 2660.0, 3220.0, 3860.0, 4580.0,
        5200.0, 5600.0, 5800.0,
    ];
    let mut min_angle = f32::INFINITY;
    for &t in &STEPS {
        let p = cam_pos + sun_dir * t;
        let ground = terrain_height(p.xz());
        let angle = (p.y - ground) / t;
        if angle < min_angle {
            min_angle = angle;
            if min_angle <= -0.006 {
                return 0.0;
            }
        }
    }
    smoothstep(-0.004, 0.022, min_angle)
}

/// Pure testable physical occlusion & atmospheric attenuation for optical sun lens glare.
/// Returns `0.0` at night (`day <= 0.05`), underwater (`cam_pos.y <= 0.0`), looking away from sun,
/// in heavy overcast/rain, or when occluded behind terrain/mountains or tree canopy.
pub fn compute_sun_flare_visibility(
    cam_pos: Vec3,
    cam_fwd: Vec3,
    sun_dir: Vec3,
    day: f32,
    overcast: f32,
    rain_intensity: f32,
    shade_rgba: Option<&[u8]>,
) -> f32 {
    if day <= 0.05 || cam_pos.y <= 0.0 || sun_dir.y <= 0.01 {
        return 0.0;
    }
    let sun_n = sun_dir.normalize_or_zero();
    let fwd_n = cam_fwd.normalize_or_zero();
    let facing = fwd_n.dot(sun_n);
    if facing <= 0.05 {
        return 0.0;
    }

    let day_vis = smoothstep(0.05, 0.28, day);
    let underwater_vis = smoothstep(0.0, 0.16, cam_pos.y);
    let weather_vis = (1.0 - smoothstep(0.18, 0.74, overcast))
        * (1.0 - smoothstep(0.06, 0.42, rain_intensity));
    if weather_vis <= 0.001 {
        return 0.0;
    }

    let facing_vis = smoothstep(0.05, 0.32, facing);
    let terrain_vis = terrain_sun_visibility(cam_pos, sun_n);
    if terrain_vis <= 0.001 {
        return 0.0;
    }
    let canopy_vis = shade_rgba
        .map(|data| canopy_sun_transmittance(cam_pos, sun_n, data))
        .unwrap_or(1.0);

    (day_vis * underwater_vis * weather_vis * facing_vis * terrain_vis * canopy_vis).clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
fn update_lens_flare(
    time: Res<Time>,
    state: Res<SceneState>,
    weather: Res<WeatherState>,
    woods: Res<Woods>,
    images: Res<Assets<Image>>,
    win: Single<&Window>,
    cam: Single<(&Transform, &Projection), With<DownsCamera>>,
    mut quad: Single<&mut Transform, (With<LensFlareQuad>, Without<DownsCamera>)>,
    mut flare_state: ResMut<LensFlareState>,
    mut mats: ResMut<Assets<LensFlareMat>>,
) {
    let (cam_tf, proj) = *cam;
    // Keep the quad strictly closest to camera so Transparent3d sorts it last (after water & mist).
    quad.translation = cam_tf.translation + cam_tf.forward().as_vec3() * 0.25;

    let tod = state.time_of_day();
    let sun_dir = tod.light_dir.normalize_or_zero();
    let cam_fwd = cam_tf.forward().as_vec3();

    let shade_data = images.get(&woods.shade).and_then(|im| im.data.as_deref());
    let base_vis = compute_sun_flare_visibility(
        cam_tf.translation,
        cam_fwd,
        sun_dir,
        tod.day,
        weather.overcast,
        weather.rain_intensity,
        shade_data,
    );

    // Project distant solar direction to normalized screen UV: (0,0) bottom-left, (1,1) top-right.
    let rel = cam_tf.rotation.inverse() * (sun_dir * 1000.0);
    let (sun_uv, frustum_fade, core_vis) = if rel.z < -1.0 && base_vis > 0.001 {
        let clip = proj.get_clip_from_view() * Vec4::new(rel.x, rel.y, rel.z, 1.0);
        if clip.w > 1e-4 {
            let ndc = clip.truncate().truncate() / clip.w;
            let uv = ndc * 0.5 + Vec2::splat(0.5);
            let clamped = uv.clamp(Vec2::ZERO, Vec2::ONE);
            let edge_dist = (uv - clamped).length();
            let frustum = 1.0 - smoothstep(0.0, 0.42, edge_dist);
            let core = 1.0 - smoothstep(0.0, 0.16, edge_dist);
            (uv, frustum, core)
        } else {
            (Vec2::splat(-2.0), 0.0, 0.0)
        }
    } else {
        (Vec2::splat(-2.0), 0.0, 0.0)
    };

    let target_vis = base_vis * frustum_fade;
    let dt = time.delta_secs().clamp(0.0, 0.05);
    let jumped = !flare_state.initialized
        || cam_tf.translation.distance_squared(flare_state.last_cam_pos) > 4.0;
    if state.smoke || jumped {
        flare_state.smoothed_vis = target_vis;
        flare_state.initialized = true;
    } else {
        let alpha = 1.0 - (-dt * 11.0).exp();
        flare_state.smoothed_vis += (target_vis - flare_state.smoothed_vis) * alpha;
    }
    flare_state.last_cam_pos = cam_tf.translation;

    let eff_vis = if flare_state.smoothed_vis < 0.002 {
        0.0
    } else {
        flare_state.smoothed_vis
    };

    let dusk = (1.0 - smoothstep(0.08, 0.36, sun_dir.y)) * tod.day.clamp(0.0, 1.0);
    let sun_tint = Vec3::new(1.0, 0.93, 0.80).lerp(Vec3::new(1.18, 0.64, 0.28), dusk);
    let aspect = win.physical_width().max(1) as f32 / win.physical_height().max(1) as f32;

    let uniforms = LensFlareUniforms {
        sun_screen: Vec4::new(sun_uv.x, sun_uv.y, eff_vis, aspect),
        tint_dusk: sun_tint.extend(dusk),
        motion: Vec4::new(time.elapsed_secs(), core_vis, sun_dir.y, 0.0),
    };
    for (_, mat) in mats.iter_mut() {
        mat.uniforms = uniforms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downs::{PHASE_MORNING, PHASE_NIGHT, PHASE_SUNSET, eval_time_of_day, overlook_view};

    #[test]
    fn lens_flare_occlusion_blocks_night_underwater_overcast_terrain_and_canopy() {
        let overlook = overlook_view();
        let cam_pos = overlook.translation;
        let cam_fwd = overlook.forward().as_vec3();

        // 1. Night: zero glare
        let night = eval_time_of_day(PHASE_NIGHT);
        let vis_night = compute_sun_flare_visibility(
            cam_pos,
            cam_fwd,
            night.light_dir,
            night.day,
            0.0,
            0.0,
            None,
        );
        assert_eq!(vis_night, 0.0, "night must have zero sun lens glare");

        // 2. Underwater: zero glare even in clear morning facing the sun
        let morning = eval_time_of_day(PHASE_MORNING);
        let vis_underwater = compute_sun_flare_visibility(
            Vec3::new(0.0, -0.45, 0.0),
            morning.light_dir,
            morning.light_dir,
            morning.day,
            0.0,
            0.0,
            None,
        );
        assert_eq!(
            vis_underwater, 0.0,
            "underwater camera must have zero sun lens glare"
        );

        // 3. Heavy overcast & rain: zero glare
        let sunset = eval_time_of_day(PHASE_SUNSET);
        let vis_overcast = compute_sun_flare_visibility(
            cam_pos,
            sunset.light_dir,
            sunset.light_dir,
            sunset.day,
            0.85,
            0.0,
            None,
        );
        assert_eq!(
            vis_overcast, 0.0,
            "heavy overcast must suppress direct sun lens glare"
        );

        let vis_rain = compute_sun_flare_visibility(
            cam_pos,
            sunset.light_dir,
            sunset.light_dir,
            sunset.day,
            0.40,
            0.75,
            None,
        );
        assert_eq!(vis_rain, 0.0, "rain must suppress sun lens glare");

        // 4. Behind terrain hill: drop camera just below local ground / behind steep hill slope
        let hill_base = Vec2::new(-58.0, 42.0);
        let low_cam = Vec3::new(
            hill_base.x,
            terrain_height(hill_base) - 4.0,
            hill_base.y,
        );
        let vis_behind_terrain = compute_sun_flare_visibility(
            low_cam,
            sunset.light_dir,
            sunset.light_dir,
            sunset.day,
            0.0,
            0.0,
            None,
        );
        assert_eq!(
            vis_behind_terrain, 0.0,
            "sun behind terrain hill must be occluded to 0.0"
        );

        // 5. Behind dense tree canopy in Woods::shade map: strongly occluded to ~0.0
        let mut dense_shade = vec![0u8; (SHADE_MAP_SIZE * SHADE_MAP_SIZE * 4) as usize];
        for px in dense_shade.chunks_exact_mut(4) {
            px[1] = 220; // ~17.2 m tall canopy everywhere
            px[2] = 250; // dense crown cover
        }
        let vis_under_canopy = compute_sun_flare_visibility(
            cam_pos,
            sunset.light_dir,
            sunset.light_dir,
            sunset.day,
            0.0,
            0.0,
            Some(&dense_shade),
        );
        assert!(
            vis_under_canopy < 0.02,
            "dense overhead canopy must occlude sun glare, got {vis_under_canopy}"
        );

        // 6. Clear open morning & sunset facing the sun: > 0.3
        let vis_morning_open = compute_sun_flare_visibility(
            cam_pos,
            morning.light_dir,
            morning.light_dir,
            morning.day,
            0.0,
            0.0,
            None,
        );
        assert!(
            vis_morning_open > 0.8,
            "clear open morning facing sun should have strong visibility, got {vis_morning_open}"
        );

        let vis_sunset_overlook = compute_sun_flare_visibility(
            cam_pos,
            cam_fwd,
            sunset.light_dir,
            sunset.day,
            0.0,
            0.0,
            None,
        );
        assert!(
            vis_sunset_overlook > 0.3,
            "clear sunset overlook facing sun should have > 0.3 visibility, got {vis_sunset_overlook}"
        );
    }
}
