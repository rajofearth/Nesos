//! Physically grounded optical sun lens glare & flare overlay (1 quad, 1 draw call).
//! Performs lightweight CPU-side raymarching against the unified terrain + mountain heightfield,
//! live `Woods::shade` canopy map, and analytic 3rd-person traveler head/shoulder/torso/lower-body
//! occluders, attenuated by weather (`overcast`, `rain_intensity`), time of day (`tod.day`),
//! underwater camera height, and frustum visibility.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{NoFrustumCulling, VisibilitySystems},
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{AsBindGroup, CompareFunction, ShaderType},
    shader::ShaderRef,
    transform::TransformSystems,
};

use super::{
    DownsCamera, SceneState, player, smoothstep, terrain_height, weather::WeatherState,
    woods::Woods,
};

const SHADE_MAP_SIZE: i32 = 1024;

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct LensFlareUniforms {
    /// xy = sun screen UV [0..1], z = effective intensity [0..1], w = viewport aspect (w/h)
    pub sun_screen: Vec4,
    /// xyz = linear HDR solar tint, w = dusk / golden-hour factor [0..1]
    pub tint_dusk: Vec4,
    /// x = elapsed time, y = on-screen core visibility [0..1], z = sun elevation, w = silhouette transmittance [0..1]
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
    smoothed_char_vis: f32,
    last_cam_pos: Vec3,
    initialized: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct OccluderCapsule {
    pub a: Vec3,
    pub b: Vec3,
    pub radius: f32,
}

impl OccluderCapsule {
    #[inline]
    pub const fn new(a: Vec3, b: Vec3, radius: f32) -> Self {
        Self { a, b, radius }
    }
}

/// Analytic 3rd-person traveler occlusion proxy matching the character's head, cloak collar,
/// broad shoulder capelet, torso, draped cloak skirt, and lower legs.
#[derive(Clone, Copy, Debug)]
pub struct TravelerOccluder {
    pub head_center: Vec3,
    pub head_radius: f32,
    pub collar: OccluderCapsule,
    pub shoulders: OccluderCapsule,
    pub torso: OccluderCapsule,
    pub lower_body: OccluderCapsule,
    pub legs: OccluderCapsule,
}

impl TravelerOccluder {
    /// Builds a standing approximation from foot-base position and lateral shoulder axis
    /// (used both in unit tests and during initial frames before the GLTF skeleton finishes loading).
    pub fn from_standing_base(base: Vec3, shoulder_axis: Vec3) -> Self {
        let axis = shoulder_axis
            .with_y(0.0)
            .try_normalize()
            .unwrap_or(Vec3::X);
        let pelvis = base + Vec3::Y * 0.92;
        let spine2 = base + Vec3::Y * 1.36;
        let head_joint = base + Vec3::Y * 1.59;
        let shoulder_mid = base + Vec3::Y * 1.41;
        Self {
            head_center: head_joint + Vec3::Y * 0.095,
            head_radius: 0.135,
            collar: OccluderCapsule::new(spine2, head_joint + Vec3::Y * 0.04, 0.155),
            shoulders: OccluderCapsule::new(
                shoulder_mid - axis * 0.255,
                shoulder_mid + axis * 0.255,
                0.165,
            ),
            torso: OccluderCapsule::new(pelvis, spine2, 0.255),
            lower_body: OccluderCapsule::new(base + Vec3::Y * 0.34, pelvis, 0.265),
            legs: OccluderCapsule::new(base + Vec3::Y * 0.08, pelvis, 0.175),
        }
    }

    /// Builds an exact live-posed occluder from world-space skeletal bone positions.
    #[allow(clippy::too_many_arguments)]
    fn from_bones(
        head: Vec3,
        neck: Option<Vec3>,
        spine2: Vec3,
        pelvis: Vec3,
        l_upper_arm: Vec3,
        r_upper_arm: Vec3,
        l_foot: Option<Vec3>,
        r_foot: Option<Vec3>,
    ) -> Self {
        let up_dir = neck
            .and_then(|n| (head - n).try_normalize())
            .or_else(|| (head - spine2).try_normalize())
            .unwrap_or(Vec3::Y);
        let shoulder_axis = (l_upper_arm - r_upper_arm)
            .try_normalize()
            .unwrap_or(Vec3::X);
        let feet_mid = match (l_foot, r_foot) {
            (Some(lf), Some(rf)) => (lf + rf) * 0.5,
            _ => pelvis - Vec3::Y * 0.88,
        };
        Self {
            head_center: head + up_dir * 0.095,
            head_radius: 0.135,
            collar: OccluderCapsule::new(spine2, head + up_dir * 0.04, 0.155),
            shoulders: OccluderCapsule::new(
                l_upper_arm + shoulder_axis * 0.085,
                r_upper_arm - shoulder_axis * 0.085,
                0.165,
            ),
            torso: OccluderCapsule::new(pelvis, spine2, 0.255),
            lower_body: OccluderCapsule::new(feet_mid.lerp(pelvis, 0.28), pelvis, 0.265),
            legs: OccluderCapsule::new(feet_mid + Vec3::Y * 0.08, pelvis, 0.175),
        }
    }
}

#[derive(Default)]
struct TravelerRig {
    head: Option<Entity>,
    neck: Option<Entity>,
    spine2: Option<Entity>,
    pelvis: Option<Entity>,
    l_upper_arm: Option<Entity>,
    r_upper_arm: Option<Entity>,
    l_foot: Option<Entity>,
    r_foot: Option<Entity>,
}

impl TravelerRig {
    fn is_bound(&self) -> bool {
        self.head.is_some()
            && self.spine2.is_some()
            && self.pelvis.is_some()
            && self.l_upper_arm.is_some()
            && self.r_upper_arm.is_some()
    }

    fn bind(&mut self, names: &Query<(Entity, &Name)>) -> bool {
        if self.is_bound() {
            return true;
        }
        for (entity, name) in names {
            match name.as_str() {
                "Bip01 Head" => self.head = Some(entity),
                "Bip01 Neck" => self.neck = Some(entity),
                "Bip01 Spine2" => self.spine2 = Some(entity),
                "Bip01 Pelvis" => self.pelvis = Some(entity),
                "Bip01 L UpperArm" => self.l_upper_arm = Some(entity),
                "Bip01 R UpperArm" => self.r_upper_arm = Some(entity),
                "Bip01 L Foot" => self.l_foot = Some(entity),
                "Bip01 R Foot" => self.r_foot = Some(entity),
                _ => {}
            }
        }
        self.is_bound()
    }

    fn sample(
        &mut self,
        names: &Query<(Entity, &Name)>,
        world_tfs: &Query<
            (&GlobalTransform, &InheritedVisibility),
            (Without<LensFlareQuad>, Without<DownsCamera>),
        >,
    ) -> Option<TravelerOccluder> {
        if !self.bind(names) {
            return None;
        }
        let get = |slot: Option<Entity>| -> Option<(Vec3, bool)> {
            let e = slot?;
            let (gtf, vis) = world_tfs.get(e).ok()?;
            Some((gtf.translation(), vis.get()))
        };
        let Some((head, head_vis)) = get(self.head) else {
            *self = Self::default();
            return None;
        };
        if !head_vis {
            return None;
        }
        let (Some((spine2, _)), Some((pelvis, _)), Some((l_arm, _)), Some((r_arm, _))) = (
            get(self.spine2),
            get(self.pelvis),
            get(self.l_upper_arm),
            get(self.r_upper_arm),
        ) else {
            *self = Self::default();
            return None;
        };
        let neck = get(self.neck).map(|(p, _)| p);
        let l_foot = get(self.l_foot).map(|(p, _)| p);
        let r_foot = get(self.r_foot).map(|(p, _)| p);
        Some(TravelerOccluder::from_bones(
            head, neck, spine2, pelvis, l_arm, r_arm, l_foot, r_foot,
        ))
    }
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
            .add_systems(
                PostUpdate,
                update_lens_flare
                    .after(TransformSystems::Propagate)
                    .after(VisibilitySystems::VisibilityPropagate),
            );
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

/// Signed angular clearance (radians) between the camera-to-sun ray and an occluding sphere.
/// Negative = ray passes inside the sphere (occluded); 0 = grazing silhouette; positive = clear.
pub fn ray_sphere_angular_margin(
    cam_pos: Vec3,
    sun_dir: Vec3,
    center: Vec3,
    radius: f32,
) -> f32 {
    let to_center = center - cam_pos;
    let dist = to_center.length();
    if dist <= 1e-4 || dist <= radius {
        return -std::f32::consts::FRAC_PI_2;
    }
    let proj = to_center.dot(sun_dir);
    if proj <= 0.0 {
        return std::f32::consts::FRAC_PI_2;
    }
    let closest_on_ray = sun_dir * proj;
    let perp = (to_center - closest_on_ray).length();
    let ray_angle = perp.atan2(proj);
    let occ_angle = (radius / dist).clamp(0.0, 1.0).asin();
    ray_angle - occ_angle
}

/// Minimum signed angular clearance (radians) between the camera-to-sun ray and a capsule `(a, b, radius)`.
pub fn ray_capsule_angular_margin(
    cam_pos: Vec3,
    sun_dir: Vec3,
    cap: OccluderCapsule,
) -> f32 {
    let seg = cap.b - cap.a;
    let e = seg.length_squared();
    let mut min_margin = ray_sphere_angular_margin(cam_pos, sun_dir, cap.a, cap.radius);
    if e <= 1e-8 {
        return min_margin;
    }
    min_margin = min_margin.min(ray_sphere_angular_margin(cam_pos, sun_dir, cap.b, cap.radius));

    // Closest point parameter `u` on segment [a, b] to ray cam_pos + t * sun_dir (t >= 0).
    let r = cam_pos - cap.a;
    let b = sun_dir.dot(seg);
    let c = sun_dir.dot(r);
    let f = seg.dot(r);
    let denom = e - b * b;
    let u = if denom > 1e-8 {
        let t = ((b * f - c * e) / denom).max(0.0);
        ((b * t + f) / e).clamp(0.0, 1.0)
    } else {
        (f / e).clamp(0.0, 1.0)
    };
    let closest_seg_pt = cap.a + seg * u;
    min_margin = min_margin.min(ray_sphere_angular_margin(
        cam_pos,
        sun_dir,
        closest_seg_pt,
        cap.radius,
    ));
    let mid_pt = (cap.a + cap.b) * 0.5;
    min_margin.min(ray_sphere_angular_margin(
        cam_pos, sun_dir, mid_pt, cap.radius,
    ))
}

/// Computes soft angular solar transmittance `[0, 1]` past a 3rd-person traveler's head sphere
/// and shoulder/collar/torso/lower-body capsules.
/// Returns `0.0` when the sun sits behind the head, collar, shoulders, or body, and smoothly
/// wraps across the solar disk penumbra as the sun peeks past the silhouette rim.
pub fn traveler_sun_visibility(
    cam_pos: Vec3,
    sun_dir: Vec3,
    occluder: &TravelerOccluder,
) -> f32 {
    let sun_n = sun_dir.normalize_or_zero();
    if sun_n == Vec3::ZERO {
        return 1.0;
    }
    let min_margin = ray_sphere_angular_margin(
        cam_pos,
        sun_n,
        occluder.head_center,
        occluder.head_radius,
    )
    .min(ray_capsule_angular_margin(cam_pos, sun_n, occluder.collar))
    .min(ray_capsule_angular_margin(cam_pos, sun_n, occluder.shoulders))
    .min(ray_capsule_angular_margin(cam_pos, sun_n, occluder.torso))
    .min(ray_capsule_angular_margin(cam_pos, sun_n, occluder.lower_body))
    .min(ray_capsule_angular_margin(cam_pos, sun_n, occluder.legs));

    // Soft angular penumbra over the solar disc + gentle silhouette edge wrap:
    // - <= -0.005 rad (~0.3 deg inside silhouette): strictly 0.0 (zero glare painted on head/cloak)
    // - 0.0 rad (grazing silhouette edge): ~0.07 subtle warm rim glow
    // - >= +0.028 rad (~1.6 deg clear of silhouette): full 1.0 visibility
    smoothstep(-0.005, 0.028, min_margin)
}

/// Pure testable physical occlusion & atmospheric attenuation for optical sun lens glare.
/// Returns `0.0` at night (`day <= 0.05`), underwater (`cam_pos.y <= 0.0`), looking away from sun,
/// in heavy overcast/rain, or when occluded behind terrain/mountains, tree canopy, or the 3P traveler.
#[allow(clippy::too_many_arguments)]
pub fn compute_sun_flare_visibility(
    cam_pos: Vec3,
    cam_fwd: Vec3,
    sun_dir: Vec3,
    day: f32,
    overcast: f32,
    rain_intensity: f32,
    shade_rgba: Option<&[u8]>,
    traveler: Option<&TravelerOccluder>,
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
    let traveler_vis = traveler
        .map(|occ| traveler_sun_visibility(cam_pos, sun_n, occ))
        .unwrap_or(1.0);
    if traveler_vis <= 0.001 {
        return 0.0;
    }
    let canopy_vis = shade_rgba
        .map(|data| canopy_sun_transmittance(cam_pos, sun_n, data))
        .unwrap_or(1.0);

    (day_vis * underwater_vis * weather_vis * facing_vis * terrain_vis * traveler_vis * canopy_vis)
        .clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
fn update_lens_flare(
    time: Res<Time>,
    state: Res<SceneState>,
    weather: Res<WeatherState>,
    woods: Res<Woods>,
    player_view: Res<player::View>,
    images: Res<Assets<Image>>,
    win: Single<&Window>,
    cam: Single<(&GlobalTransform, &Projection), With<DownsCamera>>,
    mut quad: Single<
        (&mut Transform, &mut GlobalTransform),
        (With<LensFlareQuad>, Without<DownsCamera>),
    >,
    names: Query<(Entity, &Name)>,
    world_tfs: Query<
        (&GlobalTransform, &InheritedVisibility),
        (Without<LensFlareQuad>, Without<DownsCamera>),
    >,
    mut rig: Local<TravelerRig>,
    mut flare_state: ResMut<LensFlareState>,
    mut mats: ResMut<Assets<LensFlareMat>>,
) {
    let (cam_gtf, proj) = *cam;
    let cam_pos = cam_gtf.translation();
    let cam_fwd = cam_gtf.forward().as_vec3();
    let cam_rot = cam_gtf.to_scale_rotation_translation().1;

    // Keep the quad strictly closest to camera so Transparent3d sorts it last (after water & mist).
    let (ref mut quad_tf, ref mut quad_gtf) = *quad;
    quad_tf.translation = cam_pos + cam_fwd * 0.25;
    **quad_gtf = GlobalTransform::from(**quad_tf);

    let tod = state.time_of_day();
    let sun_dir = tod.light_dir.normalize_or_zero();

    // Resolve live 3rd-person character occluder when in 3P mode (live rig bones with standing fallback).
    let traveler_occ = if player_view.third {
        rig.sample(&names, &world_tfs).or_else(|| {
            if rig.is_bound() {
                // Rig is bound but currently hidden (e.g. camera zoomed inside character body).
                None
            } else {
                let base_xz = player_view.contact(cam_pos.xz()).xy();
                let base = Vec3::new(base_xz.x, terrain_height(base_xz).max(-0.55), base_xz.y);
                (cam_pos.distance(base + Vec3::Y * 1.35) > 0.72)
                    .then(|| TravelerOccluder::from_standing_base(base, cam_gtf.right().as_vec3()))
            }
        })
    } else {
        None
    };

    let char_vis = traveler_occ
        .as_ref()
        .map(|occ| traveler_sun_visibility(cam_pos, sun_dir, occ))
        .unwrap_or(1.0);

    let shade_data = images.get(&woods.shade).and_then(|im| im.data.as_deref());
    let base_vis = compute_sun_flare_visibility(
        cam_pos,
        cam_fwd,
        sun_dir,
        tod.day,
        weather.overcast,
        weather.rain_intensity,
        shade_data,
        traveler_occ.as_ref(),
    );

    // Project distant solar direction to normalized screen UV: (0,0) bottom-left, (1,1) top-right.
    let rel = cam_rot.inverse() * (sun_dir * 1000.0);
    let (sun_uv, frustum_fade, frustum_core) = if rel.z < -1.0 && base_vis > 0.001 {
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
    let jumped = !flare_state.initialized || cam_pos.distance_squared(flare_state.last_cam_pos) > 4.0;
    if state.smoke || jumped {
        flare_state.smoothed_vis = target_vis;
        flare_state.smoothed_char_vis = char_vis;
        flare_state.initialized = true;
    } else {
        // React rapidly when entering occlusion so panning behind the character's head never
        // drags a lingering starburst over the silhouette; recover gently when peeking out.
        let vis_rate = if target_vis < flare_state.smoothed_vis {
            32.0
        } else {
            12.0
        };
        let char_rate = if char_vis < flare_state.smoothed_char_vis {
            34.0
        } else {
            14.0
        };
        flare_state.smoothed_vis +=
            (target_vis - flare_state.smoothed_vis) * (1.0 - (-dt * vis_rate).exp());
        flare_state.smoothed_char_vis +=
            (char_vis - flare_state.smoothed_char_vis) * (1.0 - (-dt * char_rate).exp());
    }
    flare_state.last_cam_pos = cam_pos;

    let eff_vis = if flare_state.smoothed_vis < 0.002 {
        0.0
    } else {
        flare_state.smoothed_vis
    };
    let core_vis = frustum_core * smoothstep(0.10, 0.78, flare_state.smoothed_char_vis);

    let dusk = (1.0 - smoothstep(0.08, 0.36, sun_dir.y)) * tod.day.clamp(0.0, 1.0);
    let sun_tint = Vec3::new(1.0, 0.93, 0.80).lerp(Vec3::new(1.18, 0.64, 0.28), dusk);
    let aspect = win.physical_width().max(1) as f32 / win.physical_height().max(1) as f32;

    let uniforms = LensFlareUniforms {
        sun_screen: Vec4::new(sun_uv.x, sun_uv.y, eff_vis, aspect),
        tint_dusk: sun_tint.extend(dusk),
        motion: Vec4::new(
            time.elapsed_secs(),
            core_vis,
            sun_dir.y,
            flare_state.smoothed_char_vis,
        ),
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
            None,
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
            None,
        );
        assert!(
            vis_sunset_overlook > 0.3,
            "clear sunset overlook facing sun should have > 0.3 visibility, got {vis_sunset_overlook}"
        );
    }

    #[test]
    fn lens_flare_third_person_character_occludes_head_body_and_restores_aside() {
        let overlook = overlook_view();
        let cam_pos = overlook.translation;
        let sunset = eval_time_of_day(PHASE_SUNSET);
        let sun_dir = sunset.light_dir.normalize();
        let right = sun_dir.cross(Vec3::Y).normalize();

        let vis_open = compute_sun_flare_visibility(
            cam_pos,
            sun_dir,
            sun_dir,
            sunset.day,
            0.0,
            0.0,
            None,
            None,
        );
        assert!(
            vis_open > 0.8,
            "unoccluded sunset facing sun should be bright, got {vis_open}"
        );

        // Place 3P traveler 2.8 m along the sun ray with head directly blocking the sun.
        let dist = 2.8;
        let ray_pt = cam_pos + sun_dir * dist;
        let base_head_block = ray_pt - Vec3::Y * 1.685;
        let occ_head = TravelerOccluder::from_standing_base(base_head_block, right);
        let vis_head = compute_sun_flare_visibility(
            cam_pos,
            sun_dir,
            sun_dir,
            sunset.day,
            0.0,
            0.0,
            None,
            Some(&occ_head),
        );
        assert_eq!(
            vis_head, 0.0,
            "3P character head between camera and sun must reduce visibility to 0.0"
        );

        // Place shoulders/collar directly between camera and sun -> 0.0.
        let base_shoulder_block = ray_pt - Vec3::Y * 1.42;
        let occ_shoulders = TravelerOccluder::from_standing_base(base_shoulder_block, right);
        let vis_shoulders = compute_sun_flare_visibility(
            cam_pos,
            sun_dir,
            sun_dir,
            sunset.day,
            0.0,
            0.0,
            None,
            Some(&occ_shoulders),
        );
        assert_eq!(
            vis_shoulders, 0.0,
            "3P character shoulders/collar between camera and sun must reduce visibility to 0.0"
        );

        // Place torso / lower cloak directly between camera and sun -> 0.0.
        let base_torso_block = ray_pt - Vec3::Y * 0.85;
        let occ_torso = TravelerOccluder::from_standing_base(base_torso_block, right);
        let vis_torso = compute_sun_flare_visibility(
            cam_pos,
            sun_dir,
            sun_dir,
            sunset.day,
            0.0,
            0.0,
            None,
            Some(&occ_torso),
        );
        assert_eq!(
            vis_torso, 0.0,
            "3P character torso/cloak between camera and sun must reduce visibility to 0.0"
        );

        // Grazing the edge of the head (just outside head_radius = 0.135 m, ~0.165 m lateral offset)
        // should yield a gentle partial rim-peek penumbra (strictly between 0 and full).
        let occ_graze = TravelerOccluder::from_standing_base(
            base_head_block + right * 0.168,
            right,
        );
        let vis_graze = traveler_sun_visibility(cam_pos, sun_dir, &occ_graze);
        assert!(
            vis_graze > 0.01 && vis_graze < 0.90,
            "grazing head silhouette should produce soft rim penumbra, got {vis_graze}"
        );

        // Stepping aside (~1.2 m laterally) restores full unoccluded visibility.
        let occ_aside = TravelerOccluder::from_standing_base(
            base_head_block + right * 1.2,
            right,
        );
        let vis_aside = compute_sun_flare_visibility(
            cam_pos,
            sun_dir,
            sun_dir,
            sunset.day,
            0.0,
            0.0,
            None,
            Some(&occ_aside),
        );
        assert!(
            (vis_aside - vis_open).abs() < 1e-4,
            "stepping aside must restore full visibility ({vis_open}), got {vis_aside}"
        );
    }
}
