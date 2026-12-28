//! Resolution, quality presets (`--res`, `--quality`, `[Q]`), AA (`--aa fxaa|msaa4|taa`),
//! hands-free Scenic Walk spline (`--tour`, `[P]`), and quiet auto-fading HUD (`[H]`).

use bevy::{
    anti_alias::{
        fxaa::{Fxaa, Sensitivity},
        taa::TemporalAntiAliasing,
    },
    asset::RenderAssetUsages,
    camera::{ClearColorConfig, RenderTarget},
    core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass},
    image::{ImageSampler, ImageSamplerDescriptor},
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    render::{
        camera::TemporalJitter,
        render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
    },
    window::WindowRef,
};

#[cfg(test)]
use super::puddle_depth;
use super::{
    DownsCamera, HudText, SceneState, river_center, river_half_width, terrain_height,
    weather::WeatherState, wind::WindField, woods::Woods,
};

pub const DEFAULT_WIDTH: u32 = 1280;
pub const DEFAULT_HEIGHT: u32 = 800;

/// Selected at launch, independent of render scale and the live grass budget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AntiAliasing {
    #[default]
    Fxaa,
    Msaa4,
    Taa,
    Off,
}

impl AntiAliasing {
    pub fn parse(spec: &str) -> Option<Self> {
        match spec.trim().to_ascii_lowercase().as_str() {
            "fxaa" => Some(Self::Fxaa),
            "msaa4" => Some(Self::Msaa4),
            "taa" => Some(Self::Taa),
            "off" | "none" => Some(Self::Off),
            _ => None,
        }
    }

    pub fn apply(self, camera: &mut EntityCommands) {
        match self {
            Self::Fxaa => {
                // Preserve low-contrast blade texture while smoothing silhouettes.
                camera.insert((
                    Msaa::Off,
                    Fxaa {
                        edge_threshold: Sensitivity::Medium,
                        ..default()
                    },
                ));
            }
            Self::Msaa4 => {
                camera.insert(Msaa::Sample4);
            }
            Self::Taa => {
                // Bevy requires DepthPrepass, MotionVectorPrepass and TemporalJitter
                // automatically. Our custom draws still lack prepass coverage.
                warn!(
                    "Experimental TAA: terrain, foliage and water lack motion vectors. Movement can leave trails."
                );
                camera.insert((Msaa::Off, TemporalAntiAliasing::default()));
            }
            Self::Off => {
                camera.insert(Msaa::Off);
            }
        }
    }

    /// Safely switches AA live on an existing camera entity, removing stale AA/prepass components first.
    pub fn apply_live(self, camera: &mut EntityCommands) {
        camera.remove::<(
            Fxaa,
            TemporalAntiAliasing,
            DepthPrepass,
            MotionVectorPrepass,
            TemporalJitter,
        )>();
        self.apply(camera);
    }
}

/// Rendering quality tier controlling grass/flora cell budgets and view distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QualityPreset {
    High,
    Balanced,
    Performance,
}

/// Smoothly coordinated grass & ecological flora budget for a quality preset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrassQualityBudget {
    /// Deterministic per-cell keep fraction for tall fescue rings (`0.0..=1.0`).
    pub fescue_density: f32,
    /// Deterministic per-cell keep fraction for under-grass & ecological flora (`0.0..=1.0`).
    pub flora_density: f32,
    /// Distance multiplier for tall fescue rings (coordinated with overlap handoffs).
    pub fescue_distance: f32,
    /// Distance multiplier for under-grass & ecological flora layers.
    pub flora_distance: f32,
    /// Subtle blade width compensation so thinned turf still reads lush and seamless.
    pub blade_width_mul: f32,
}

impl QualityPreset {
    pub fn parse(spec: &str) -> Option<Self> {
        match spec.trim().to_ascii_lowercase().as_str() {
            "high" => Some(Self::High),
            "balanced" | "bal" | "medium" | "med" => Some(Self::Balanced),
            "perf" | "performance" | "low" => Some(Self::Performance),
            _ => None,
        }
    }

    /// Auto-selects `High` at <=1600px wide (including 1280x800) and `Balanced` above 1600px width.
    pub fn auto_for_resolution(width: u32, _height: u32) -> Self {
        if width > 1600 {
            Self::Balanced
        } else {
            Self::High
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::High => Self::Balanced,
            Self::Balanced => Self::Performance,
            Self::Performance => Self::High,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Balanced => "Balanced",
            Self::Performance => "Performance",
        }
    }

    pub fn grass_budget(self) -> GrassQualityBudget {
        match self {
            Self::High => GrassQualityBudget {
                fescue_density: 1.0,
                flora_density: 1.0,
                fescue_distance: 1.0,
                flora_distance: 1.0,
                blade_width_mul: 1.0,
            },
            Self::Balanced => GrassQualityBudget {
                fescue_density: 0.78,
                flora_density: 0.70,
                fescue_distance: 0.85,
                flora_distance: 0.78,
                blade_width_mul: 1.08,
            },
            #[cfg(target_arch = "wasm32")]
            Self::Performance => GrassQualityBudget {
                fescue_density: 0.34,
                flora_density: 0.32,
                fescue_distance: 0.58,
                flora_distance: 0.52,
                blade_width_mul: 1.32,
            },
            #[cfg(not(target_arch = "wasm32"))]
            Self::Performance => GrassQualityBudget {
                fescue_density: 0.56,
                flora_density: 0.48,
                fescue_distance: 0.72,
                flora_distance: 0.62,
                blade_width_mul: 1.16,
            },
        }
    }

    /// Internal 3D render resolution scale for a target window width (`1.0` = native direct rendering).
    /// High always renders natively; Balanced/Performance scale internal 3D resolution smoothly on
    /// high-res displays while keeping the HUD at crisp native window resolution.
    pub fn render_scale(self, win_width: u32) -> f32 {
        match self {
            Self::High => 1.0,
            Self::Balanced => {
                if win_width > 1440 {
                    0.78
                } else {
                    1.0
                }
            }
            Self::Performance => {
                if cfg!(target_arch = "wasm32") {
                    0.625
                } else if win_width > 1280 {
                    0.67
                } else {
                    0.85
                }
            }
        }
    }
}

/// Computes even internal 3D render dimensions `(w, h)` for a preset and physical window size.
pub fn scaled_render_dims(preset: QualityPreset, win_w: u32, win_h: u32) -> (u32, u32, f32) {
    let scale = preset.render_scale(win_w);
    if (scale - 1.0).abs() < 1e-4 {
        return (win_w.max(1), win_h.max(1), 1.0);
    }
    let even = |v: f32| ((v.round() as u32) & !1).max(320);
    (even(win_w as f32 * scale), even(win_h as f32 * scale), scale)
}

/// Parses a `WxH` resolution string such as `1920x1129` or `1280X800`.
pub fn parse_resolution(spec: &str) -> Option<(u32, u32)> {
    let trimmed = spec.trim();
    let (w_str, h_str) = trimmed.split_once('x').or_else(|| trimmed.split_once('X'))?;
    let w: u32 = w_str.trim().parse().ok()?;
    let h: u32 = h_str.trim().parse().ok()?;
    if (320..=7680).contains(&w) && (240..=4320).contains(&h) {
        Some((w, h))
    } else {
        None
    }
}

/// Parsed CLI launch configuration for window resolution, quality tier, tour, and HUD flags.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaunchConfig {
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub vsync: bool,
    pub quality: QualityPreset,
    pub aa: AntiAliasing,
    pub res_overridden: bool,
    pub quality_overridden: bool,
    pub aa_overridden: bool,
    pub tour: bool,
    pub clean: bool,
}

impl LaunchConfig {
    pub fn from_env() -> Self {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let smoke = args.iter().any(|a| a == "--smoke");
        let mut cfg = Self::from_args(args.iter());
        if !smoke {
            let saved = super::menu::SavedSettings::load_from_disk();
            if !cfg.res_overridden {
                let (w, h) = saved.resolution();
                cfg.width = w;
                cfg.height = h;
                cfg.fullscreen = saved.fullscreen;
            }
            if !cfg.quality_overridden {
                cfg.quality = saved.quality;
            }
            if !cfg.aa_overridden {
                cfg.aa = saved.aa;
            }
            cfg.vsync = saved.vsync;
        }
        cfg
    }

    pub fn from_args<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut width = DEFAULT_WIDTH;
        let mut height = DEFAULT_HEIGHT;
        let mut res_overridden = false;
        let mut explicit_quality: Option<QualityPreset> = None;
        let mut explicit_aa: Option<AntiAliasing> = None;
        let mut tour = false;
        let mut clean = false;

        let list: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
        let mut i = 0;
        while i < list.len() {
            let arg = list[i].as_str();
            if arg == "--res" {
                if let Some(val) = list.get(i + 1)
                    && let Some((w, h)) = parse_resolution(val)
                {
                    width = w;
                    height = h;
                    res_overridden = true;
                    i += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--res=") {
                if let Some((w, h)) = parse_resolution(val) {
                    width = w;
                    height = h;
                    res_overridden = true;
                }
            } else if arg == "--quality" {
                if let Some(val) = list.get(i + 1)
                    && let Some(q) = QualityPreset::parse(val)
                {
                    explicit_quality = Some(q);
                    i += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--quality=") {
                if let Some(q) = QualityPreset::parse(val) {
                    explicit_quality = Some(q);
                }
            } else if arg == "--aa" {
                if let Some(val) = list.get(i + 1)
                    && let Some(mode) = AntiAliasing::parse(val)
                {
                    explicit_aa = Some(mode);
                    i += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--aa=") {
                if let Some(mode) = AntiAliasing::parse(val) {
                    explicit_aa = Some(mode);
                }
            } else if arg == "--tour" {
                tour = true;
            } else if arg == "--clean" {
                clean = true;
            }
            i += 1;
        }

        let quality =
            explicit_quality.unwrap_or_else(|| QualityPreset::auto_for_resolution(width, height));
        let aa = explicit_aa.unwrap_or_default();
        Self {
            width,
            height,
            fullscreen: false,
            vsync: false,
            quality,
            aa,
            res_overridden,
            quality_overridden: explicit_quality.is_some(),
            aa_overridden: explicit_aa.is_some(),
            tour,
            clean,
        }
    }
}

/// Live mutable quality preset resource shared with `grass.rs` and HUD.
#[derive(Resource, Clone, Copy, Debug)]
pub struct QualityState {
    pub preset: QualityPreset,
    pub dirty: bool,
}

impl QualityState {
    pub fn new(preset: QualityPreset) -> Self {
        Self {
            preset,
            dirty: true,
        }
    }

    pub fn cycle(&mut self) {
        self.preset = self.preset.next();
        self.dirty = true;
    }
}

/// Waypoint along the closed Scenic Walk loop with an optional gaze target bias.
#[derive(Clone, Copy, Debug)]
pub struct TourStop {
    pub pos: Vec2,
    pub gaze_bias: Vec2,
    pub gaze_weight: f32,
}

/// Builds the closed scenic walk loop:
/// oak/birch overlook -> sunlit birch grove -> mossy riverbanks -> cattails & fish -> wildflower meadow.
pub fn scenic_waypoints() -> Vec<TourStop> {
    let bank_x = |z: f32, offset: f32| river_center(z) - river_half_width(z) - offset;
    vec![
        // 0: Oak & silver-birch overlook framing the valley
        TourStop {
            pos: Vec2::new(-58.0, 42.0),
            gaze_bias: Vec2::new(14.0, -44.0),
            gaze_weight: 0.42,
        },
        // 1: Entering the sunlit birch & oak grove corridor (clears (-59,28) and (-41,43))
        TourStop {
            pos: Vec2::new(-51.5, 32.0),
            gaze_bias: Vec2::new(-44.0, 18.0),
            gaze_weight: 0.25,
        },
        // 2: Gliding through the sunlit birch grove (clears (-55,20), (-33,17), (-45.5,5.5))
        TourStop {
            pos: Vec2::new(-43.5, 19.5),
            gaze_bias: Vec2::new(-28.0, -4.0),
            gaze_weight: 0.22,
        },
        // 3: Descending down the grassy bank toward the water
        TourStop {
            pos: Vec2::new(bank_x(4.0, 12.0), 4.0),
            gaze_bias: Vec2::new(river_center(-10.0), -10.0),
            gaze_weight: 0.35,
        },
        // 4: Mossy riverbank overlook beside boulders and emergent reeds
        TourStop {
            pos: Vec2::new(bank_x(-10.0, 6.8), -10.0),
            gaze_bias: Vec2::new(river_center(-26.0) + 2.0, -26.0),
            gaze_weight: 0.48,
        },
        // 5: Along the cattails, mossy stones & swimming fish pods
        TourStop {
            pos: Vec2::new(bank_x(-30.0, 6.8), -30.0),
            gaze_bias: Vec2::new(river_center(-46.0) + 1.5, -46.0),
            gaze_weight: 0.50,
        },
        // 6: Lower river bend cattails looking across the riffles
        TourStop {
            pos: Vec2::new(bank_x(-50.0, 7.6), -50.0),
            gaze_bias: Vec2::new(river_center(-60.0), -60.0),
            gaze_weight: 0.38,
        },
        // 7: Sweeping out onto the sunlit wildflower meadow above the floodplain
        TourStop {
            pos: Vec2::new(-56.0, -38.0),
            gaze_bias: Vec2::new(-70.0, -6.0),
            gaze_weight: 0.20,
        },
        // 8: Across the rolling wildflower & clover ridge
        TourStop {
            pos: Vec2::new(-68.0, -6.0),
            gaze_bias: Vec2::new(-56.0, 26.0),
            gaze_weight: 0.22,
        },
        // 9: Ascending gently along the open chalk meadow back toward the overlook
        TourStop {
            pos: Vec2::new(-72.0, 22.0),
            gaze_bias: Vec2::new(-46.0, 36.0),
            gaze_weight: 0.25,
        },
    ]
}

fn catmull_rom(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

/// Evaluates position, forward look target, and dry-ground elevation along the closed spline `u in [0, 1)`.
pub fn sample_scenic_spline(stops: &[TourStop], u: f32) -> (Vec2, Vec2) {
    let n = stops.len();
    let wrapped = u.rem_euclid(1.0) * n as f32;
    let seg = (wrapped.floor() as usize) % n;
    let t = wrapped - wrapped.floor();

    let p0 = stops[(seg + n - 1) % n].pos;
    let p1 = stops[seg].pos;
    let p2 = stops[(seg + 1) % n].pos;
    let p3 = stops[(seg + 2) % n].pos;
    let pos = catmull_rom(p0, p1, p2, p3, t);

    // Look smoothly ahead along the spline, softly blended with the landmark gaze target.
    let ahead_u = (u + 0.032).rem_euclid(1.0) * n as f32;
    let aseg = (ahead_u.floor() as usize) % n;
    let at = ahead_u - ahead_u.floor();
    let ahead_pos = catmull_rom(
        stops[(aseg + n - 1) % n].pos,
        stops[aseg].pos,
        stops[(aseg + 1) % n].pos,
        stops[(aseg + 2) % n].pos,
        at,
    );

    let w = stops[seg]
        .gaze_weight
        .lerp(stops[(seg + 1) % n].gaze_weight, t);
    let bias = stops[seg].gaze_bias.lerp(stops[(seg + 1) % n].gaze_bias, t);
    let look_target = ahead_pos.lerp(bias, w);
    (pos, look_target)
}

/// Nudges a candidate XZ point gently clear of nearby trunks while staying on dry ground.
pub fn steer_clear_of_trunks(p: Vec2, trunks: &[(Vec2, f32)]) -> Vec2 {
    let mut q = p;
    for &(root, radius) in trunks {
        let safe = radius + 0.85;
        let delta = q - root;
        let d2 = delta.length_squared();
        if d2 < safe * safe {
            let dir = delta.try_normalize().unwrap_or(Vec2::X);
            q = root + dir * safe;
        }
    }
    q
}

/// Optional hands-free Scenic Walk controller.
/// Only active when `--tour` is passed or toggled via `[P]`.
/// Any manual WASD movement or mouse look immediately hands back full manual control.
#[derive(Resource)]
pub struct ScenicTour {
    pub active: bool,
    pub progress: f32,
    pub speed_per_sec: f32,
    pub stops: Vec<TourStop>,
    smoothed_y: f32,
}

impl ScenicTour {
    pub fn new(active: bool) -> Self {
        let stops = scenic_waypoints();
        let start_y = terrain_height(stops[0].pos).max(0.45) + 1.78;
        Self {
            active,
            progress: 0.0,
            // ~85 seconds for one calm full valley loop (~3.6 m/s walking pace)
            speed_per_sec: 1.0 / 85.0,
            stops,
            smoothed_y: start_y,
        }
    }

    /// Finds the closest progress `u` on the spline to `pos` so toggling `[P]` resumes smoothly nearby.
    pub fn nearest_progress(&self, pos: Vec2) -> f32 {
        let samples = 160;
        let mut best_u = 0.0f32;
        let mut best_d2 = f32::INFINITY;
        for i in 0..samples {
            let u = i as f32 / samples as f32;
            let (p, _) = sample_scenic_spline(&self.stops, u);
            let d2 = p.distance_squared(pos);
            if d2 < best_d2 {
                best_d2 = d2;
                best_u = u;
            }
        }
        best_u
    }
}

/// Controls hint visibility & auto-fade timer (`[H]` toggles manually; fades out smoothly after ~6s).
#[derive(Resource)]
pub struct HudHintState {
    pub elapsed: f32,
    pub pinned: Option<bool>,
    pub clean: bool,
    pub smoke: bool,
    pub hud_dirty: bool,
}

impl HudHintState {
    pub fn new(clean: bool, smoke: bool) -> Self {
        Self {
            elapsed: 0.0,
            pinned: None,
            clean,
            smoke,
            hud_dirty: true,
        }
    }

    pub fn toggle(&mut self) {
        let currently_visible = self.alpha() > 0.05;
        self.pinned = Some(!currently_visible);
    }

    /// Computes hint opacity in `0.0..=1.0`: visible for 4.8s, fades cleanly to 0 by 6.0s.
    pub fn alpha(&self) -> f32 {
        if self.clean || self.smoke {
            return 0.0;
        }
        if let Some(show) = self.pinned {
            return if show { 1.0 } else { 0.0 };
        }
        if self.elapsed < 4.8 {
            1.0
        } else if self.elapsed < 6.0 {
            1.0 - (self.elapsed - 4.8) / 1.2
        } else {
            0.0
        }
    }
}

#[derive(Component)]
pub struct HudHintPill;

#[derive(Component)]
pub struct HudHintText;

#[derive(Component)]
struct ScaleBlitCamera;

#[derive(Component)]
struct ScaleBlitNode;

#[derive(Resource)]
struct RenderScaleState {
    target_image: Option<Handle<Image>>,
    blit_camera: Option<Entity>,
    active_dims: (u32, u32),
    active_scale: f32,
}

fn make_scaled_target_image(images: &mut Assets<Image>, width: u32, height: u32) -> Handle<Image> {
    let mut img = Image::new_fill(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    images.add(img)
}

pub struct QualityHudPlugin;

impl Plugin for QualityHudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, init_hud_and_quality.after(super::setup))
            .add_systems(PostUpdate, reset_taa_history)
            .add_systems(
                Update,
                (
                    handle_quality_and_tour_input.before(super::control),
                    sync_quality_to_grass.after(handle_quality_and_tour_input),
                    sync_render_scale.after(sync_quality_to_grass),
                    step_scenic_tour.after(super::control),
                    update_hud_hint.after(step_scenic_tour),
                ),
            );
    }
}

// Discard unrelated history after view jumps or a change of render target.
fn reset_taa_history(
    keys: Res<ButtonInput<KeyCode>>,
    scale: Res<RenderScaleState>,
    mut cameras: Query<&mut TemporalAntiAliasing, With<DownsCamera>>,
) {
    if scale.is_changed()
        || keys.any_just_pressed([
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
        ])
    {
        for mut taa in &mut cameras {
            taa.reset = true;
        }
    }
}

fn init_hud_and_quality(
    mut commands: Commands,
    launch: Res<LaunchConfig>,
    state: Res<SceneState>,
    mut images: ResMut<Assets<Image>>,
    mut cam3d: Single<(Entity, &mut Camera), With<DownsCamera>>,
) {
    commands.insert_resource(QualityState::new(launch.quality));
    commands.insert_resource(ScenicTour::new(launch.tour));
    commands.insert_resource(HudHintState::new(launch.clean, state.smoke));

    let (rw, rh, scale) = scaled_render_dims(launch.quality, launch.width, launch.height);
    let (target_image, blit_camera) = if scale < 0.999 {
        let handle = make_scaled_target_image(&mut images, rw, rh);
        cam3d.1.target = RenderTarget::Image(handle.clone().into());
        commands.entity(cam3d.0).remove::<IsDefaultUiCamera>();
        let cam2d = commands
            .spawn((
                ScaleBlitCamera,
                Camera2d,
                Camera {
                    order: 1,
                    clear_color: ClearColorConfig::None,
                    ..default()
                },
                IsDefaultUiCamera,
                Msaa::Off,
            ))
            .id();
        (Some(handle), Some(cam2d))
    } else {
        commands.entity(cam3d.0).insert(IsDefaultUiCamera);
        (None, None)
    };

    let blit_handle = target_image.clone().unwrap_or_default();
    commands.spawn((
        ScaleBlitNode,
        if blit_camera.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
        GlobalZIndex(-10),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode::new(blit_handle),
    ));
    commands.insert_resource(RenderScaleState {
        target_image,
        blit_camera,
        active_dims: (rw, rh),
        active_scale: scale,
    });

    // Subtle auto-fading bottom-left controls hint (quiet dark pill, single accent, no clutter).
    let initial_vis = if launch.clean || state.smoke {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    commands
        .spawn((
            HudHintPill,
            initial_vis,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(16),
                left: px(16),
                padding: UiRect::axes(px(12), px(7)),
                ..default()
            },
            BorderRadius::all(px(6)),
            BackgroundColor(Color::srgba(0.03, 0.04, 0.05, 0.58)),
        ))
        .with_children(|parent| {
            parent.spawn((
                HudHintText,
                Text::new(hint_copy(launch.tour)),
                TextFont {
                    font_size: 12.5,
                    ..default()
                },
                TextColor(Color::srgba(0.92, 0.91, 0.87, 0.90)),
            ));
        });
}

fn hint_copy(tour_active: bool) -> &'static str {
    if tour_active {
        "Scenic walk  |  move or look to take control  |  Esc menu  |  P stop  |  H help"
    } else if cfg!(target_arch = "wasm32") {
        "Drag to look  |  WASD move  |  Esc menu  |  V camera  |  P scenic walk  |  M mute"
    } else {
        "Esc menu  |  WASD move  |  V camera  |  P scenic walk  |  F11 fullscreen  |  H help"
    }
}

/// Checks `[Q]` (cycle quality), `[P]` (toggle scenic walk), `[H]` (toggle help),
/// and immediately cancels Scenic Walk whenever the user presses WASD/arrows/1-5 or moves the mouse.
#[allow(clippy::too_many_arguments)]
fn handle_quality_and_tour_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<AccumulatedMouseMotion>,
    win: Single<&Window>,
    state: Res<SceneState>,
    menu: Res<super::menu::MenuState>,
    cam: Single<&Transform, With<DownsCamera>>,
    mut quality: ResMut<QualityState>,
    mut tour: ResMut<ScenicTour>,
    mut hint: ResMut<HudHintState>,
) {
    if menu.is_open() {
        return;
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        quality.cycle();
        hint.hud_dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyH) {
        hint.toggle();
    }
    if keys.just_pressed(KeyCode::F1) {
        hint.hud_dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyP) {
        tour.active = !tour.active;
        if tour.active {
            tour.progress = tour.nearest_progress(cam.translation.xz());
            tour.smoothed_y = cam.translation.y;
        }
        hint.hud_dirty = true;
    }

    // NEVER hijack manual controls: any movement key, view hotkey, or mouse look exits Scenic Walk immediately.
    if tour.active && !state.smoke && win.focused {
        let manual_move = keys.any_pressed([
            KeyCode::KeyW,
            KeyCode::KeyA,
            KeyCode::KeyS,
            KeyCode::KeyD,
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
        ]);
        let view_jump = keys.any_just_pressed([
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
        ]);
        let mouse_moved = mouse.delta.length_squared() > 0.25;
        if manual_move || view_jump || mouse_moved {
            tour.active = false;
            hint.hud_dirty = true;
        }
    }
}

fn sync_quality_to_grass(
    mut quality: ResMut<QualityState>,
    mut rings: Query<&mut super::grass::GrassRing>,
) {
    if !quality.dirty {
        return;
    }
    super::grass::apply_quality_preset(quality.preset, &mut rings);
    quality.dirty = false;
}

fn sync_render_scale(
    mut commands: Commands,
    quality: Res<QualityState>,
    win: Single<&Window>,
    mut images: ResMut<Assets<Image>>,
    mut scale_state: ResMut<RenderScaleState>,
    mut cam3d: Single<(Entity, &mut Camera), (With<DownsCamera>, Without<ScaleBlitCamera>)>,
    mut blit_node: Single<(&mut Visibility, &mut ImageNode), With<ScaleBlitNode>>,
) {
    let win_w = win.physical_width().max(320);
    let win_h = win.physical_height().max(240);
    let (want_w, want_h, want_scale) = scaled_render_dims(quality.preset, win_w, win_h);
    if scale_state.active_dims == (want_w, want_h)
        && (scale_state.active_scale - want_scale).abs() < 1e-4
    {
        return;
    }

    if want_scale < 0.999 {
        let handle = match &scale_state.target_image {
            Some(existing) => {
                if let Some(img) = images.get_mut(existing) {
                    img.resize(Extent3d {
                        width: want_w,
                        height: want_h,
                        depth_or_array_layers: 1,
                    });
                }
                existing.clone()
            }
            None => {
                let h = make_scaled_target_image(&mut images, want_w, want_h);
                scale_state.target_image = Some(h.clone());
                h
            }
        };
        cam3d.1.target = RenderTarget::Image(handle.clone().into());
        commands.entity(cam3d.0).remove::<IsDefaultUiCamera>();
        if scale_state.blit_camera.is_none() {
            let cam2d = commands
                .spawn((
                    ScaleBlitCamera,
                    Camera2d,
                    Camera {
                        order: 1,
                        clear_color: ClearColorConfig::None,
                        ..default()
                    },
                    IsDefaultUiCamera,
                    Msaa::Off,
                ))
                .id();
            scale_state.blit_camera = Some(cam2d);
        }
        *blit_node.0 = Visibility::Inherited;
        blit_node.1.image = handle;
    } else {
        cam3d.1.target = RenderTarget::Window(WindowRef::Primary);
        commands.entity(cam3d.0).insert(IsDefaultUiCamera);
        if let Some(cam2d) = scale_state.blit_camera.take() {
            commands.entity(cam2d).despawn();
        }
        *blit_node.0 = Visibility::Hidden;
    }
    scale_state.active_dims = (want_w, want_h);
    scale_state.active_scale = want_scale;
}

fn step_scenic_tour(
    time: Res<Time>,
    woods: Res<Woods>,
    menu: Res<super::menu::MenuState>,
    mut tour: ResMut<ScenicTour>,
    mut cam: Single<&mut Transform, With<DownsCamera>>,
) {
    if !tour.active || menu.is_open() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    tour.progress = (tour.progress + tour.speed_per_sec * dt).rem_euclid(1.0);
    let (spline_xz, look_xz) = sample_scenic_spline(&tour.stops, tour.progress);

    // Collect nearby trunks for smooth avoidance, then pass motion through woods.walk for hard safety.
    let mut nearby_trunks = Vec::new();
    for (base, size, breadth) in woods.planting() {
        let root = base.xz();
        if root.distance_squared(spline_xz) < 16.0 {
            nearby_trunks.push((root, 0.30 + 0.09 * size * breadth));
        }
    }
    let target_xz = steer_clear_of_trunks(spline_xz, &nearby_trunks);

    let current_xz = cam.translation.xz();
    let blend = 1.0 - (-dt * 2.8).exp();
    let step = (target_xz - current_xz) * blend;
    let safe_xz = woods.walk(current_xz, step);

    let ground = terrain_height(safe_xz).max(0.45);
    let target_y = ground + 1.78;
    let y_blend = 1.0 - (-dt * 3.5).exp();
    tour.smoothed_y += (target_y - tour.smoothed_y) * y_blend;

    cam.translation = Vec3::new(safe_xz.x, tour.smoothed_y, safe_xz.y);

    let look_y = terrain_height(look_xz).max(0.2) + 1.45;
    let desired_rot = Transform::from_translation(cam.translation)
        .looking_at(Vec3::new(look_xz.x, look_y, look_xz.y), Vec3::Y)
        .rotation;
    let rot_blend = 1.0 - (-dt * 2.2).exp();
    cam.rotation = cam.rotation.slerp(desired_rot, rot_blend);
}

#[allow(clippy::too_many_arguments)]
fn update_hud_hint(
    real_time: Res<Time<Real>>,
    state: Res<SceneState>,
    menu: Res<super::menu::MenuState>,
    quality: Res<QualityState>,
    tour: Res<ScenicTour>,
    wind_field: Res<WindField>,
    weather: Res<WeatherState>,
    win: Single<&Window>,
    cam: Single<&Transform, With<DownsCamera>>,
    mut hint: ResMut<HudHintState>,
    mut pill_q: Query<(&mut Visibility, &mut BackgroundColor), With<HudHintPill>>,
    mut hint_text_q: Query<(&mut Text, &mut TextColor), (With<HudHintText>, Without<HudText>)>,
    mut hud_text: Single<&mut Text, With<HudText>>,
) {
    hint.elapsed += real_time.delta_secs().min(0.1);
    let alpha = if menu.is_open() { 0.0 } else { hint.alpha() };

    for (mut vis, mut bg) in &mut pill_q {
        if alpha <= 0.01 {
            *vis = Visibility::Hidden;
        } else {
            *vis = Visibility::Inherited;
            bg.0 = Color::srgba(0.03, 0.04, 0.05, 0.58 * alpha);
        }
    }
    for (mut text, mut color) in &mut hint_text_q {
        let want = hint_copy(tour.active);
        if text.0 != want {
            text.0 = want.to_string();
        }
        color.0 = Color::srgba(0.92, 0.91, 0.87, 0.90 * alpha);
    }

    // Refresh top-right status pill immediately when preset or tour toggles (without waiting 1s).
    if hint.hud_dirty {
        hint.hud_dirty = false;
        hud_text.0 = format_hud_pill(
            state.fps,
            state.hud_expanded,
            quality.preset,
            tour.active,
            &wind_field,
            &weather,
            &win,
            cam.translation,
        );
    }
}

/// Quiet top-right status pill formatter (or expanded `[F1]` diagnostics).
#[allow(clippy::too_many_arguments)]
pub fn format_hud_pill(
    fps: f64,
    expanded: bool,
    quality: QualityPreset,
    tour_active: bool,
    wind_field: &WindField,
    weather: &WeatherState,
    win: &Window,
    cam_pos: Vec3,
) -> String {
    let fps_str = if fps >= 0.5 {
        format!("{fps:.0} fps")
    } else {
        "-- fps".to_string()
    };
    if expanded {
        let sync = if win.present_mode == bevy::window::PresentMode::AutoNoVsync {
            "Uncapped"
        } else {
            "VSync"
        };
        let (rw, rh, scale) =
            scaled_render_dims(quality, win.physical_width(), win.physical_height());
        let scale_tag = if scale < 0.999 {
            format!(" ({rw}x{rh} @ {:.0}%)", scale * 100.0)
        } else {
            String::new()
        };
        let tour_str = if tour_active { "On" } else { "Off" };
        format!(
            "DOWNS  {fps_str} ({:.1} ms, {sync})  {}x{}{scale_tag}  {}\nWind [G]: {}   Weather [R]: {}   Quality [Q]: {}   Tour [P]: {tour_str}\nSun [T]   VSync [V]   Help [H]   Views [1-5]   XYZ {:.0}, {:.1}, {:.0}",
            1000.0 / fps.max(1.0),
            win.physical_width(),
            win.physical_height(),
            quality.label(),
            wind_field.preset_name(),
            weather.label(),
            quality.label(),
            cam_pos.x,
            cam_pos.y,
            cam_pos.z,
        )
    } else {
        let mut parts = vec![fps_str, quality.label().to_string()];
        if tour_active {
            parts.push("Tour".to_string());
        }
        if weather.label() != "Clear" {
            parts.push(weather.label().to_string());
        }
        parts.join("  |  ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aa_defaults_to_fxaa_and_does_not_consume_adjacent_flags() {
        assert_eq!(LaunchConfig::from_args(["--clean"]).aa, AntiAliasing::Fxaa);
        assert_eq!(LaunchConfig::from_args(["--aa"]).aa, AntiAliasing::Fxaa);
        let config = LaunchConfig::from_args(["--aa", "--tour", "--aa=unknown"]);
        assert_eq!(config.aa, AntiAliasing::Fxaa);
        assert!(config.tour);
        let config = LaunchConfig::from_args(["--aa=taa", "--aa", "MSAA4", "--aa=bad"]);
        assert_eq!(config.aa, AntiAliasing::Msaa4);
    }

    #[test]
    fn aa_is_independent_of_quality_and_resolution() {
        for (name, mode) in [
            ("fxaa", AntiAliasing::Fxaa),
            ("msaa4", AntiAliasing::Msaa4),
            ("taa", AntiAliasing::Taa),
        ] {
            let auto = LaunchConfig::from_args(["--aa", name, "--res=1920x1129"]);
            assert_eq!(auto.aa, mode);
            assert_eq!(auto.quality, QualityPreset::Balanced);
            assert!(!auto.quality_overridden);
            for preset in [
                QualityPreset::High,
                QualityPreset::Balanced,
                QualityPreset::Performance,
            ] {
                let aa = format!("--aa={name}");
                let config = LaunchConfig::from_args(["--quality", preset.label(), &aa]);
                assert_eq!((config.aa, config.quality), (mode, preset));
            }
        }
    }

    #[test]
    fn camera_aa_modes_are_exclusive_and_only_taa_requests_prepasses() {
        use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass};
        let mut world = World::new();
        for mode in [AntiAliasing::Fxaa, AntiAliasing::Msaa4, AntiAliasing::Taa] {
            let id = world.spawn_empty().id();
            mode.apply(&mut world.commands().entity(id));
            world.flush();
            let camera = world.entity(id);
            let taa = mode == AntiAliasing::Taa;
            assert_eq!(camera.contains::<Fxaa>(), mode == AntiAliasing::Fxaa);
            assert_eq!(camera.contains::<TemporalAntiAliasing>(), taa);
            assert_eq!(camera.contains::<DepthPrepass>(), taa);
            assert_eq!(camera.contains::<MotionVectorPrepass>(), taa);
            let samples = if mode == AntiAliasing::Msaa4 { 4 } else { 1 };
            assert_eq!(camera.get::<Msaa>().unwrap().samples(), samples);
        }

        // Verify live switching cleanly removes previous AA/prepass components.
        let id = world.spawn_empty().id();
        for mode in [
            AntiAliasing::Fxaa,
            AntiAliasing::Taa,
            AntiAliasing::Msaa4,
            AntiAliasing::Off,
            AntiAliasing::Fxaa,
        ] {
            mode.apply_live(&mut world.commands().entity(id));
            world.flush();
            let camera = world.entity(id);
            let taa = mode == AntiAliasing::Taa;
            assert_eq!(camera.contains::<Fxaa>(), mode == AntiAliasing::Fxaa);
            assert_eq!(camera.contains::<TemporalAntiAliasing>(), taa);
            assert_eq!(camera.contains::<DepthPrepass>(), taa);
            assert_eq!(camera.contains::<MotionVectorPrepass>(), taa);
            let samples = if mode == AntiAliasing::Msaa4 { 4 } else { 1 };
            assert_eq!(camera.get::<Msaa>().unwrap().samples(), samples);
        }
    }

    #[test]
    fn parse_res_handles_valid_and_invalid_inputs() {
        assert_eq!(parse_resolution("1920x1129"), Some((1920, 1129)));
        assert_eq!(parse_resolution("1280X800"), Some((1280, 800)));
        assert_eq!(parse_resolution(" 2560x1440 "), Some((2560, 1440)));
        assert_eq!(parse_resolution("100x100"), None);
        assert_eq!(parse_resolution("9999x1080"), None);
        assert_eq!(parse_resolution("1920"), None);
        assert_eq!(parse_resolution("abcxdef"), None);
    }

    #[test]
    fn launch_config_auto_selects_quality_and_respects_overrides() {
        let def = LaunchConfig::from_args::<[&str; 0], _>([]);
        assert_eq!((def.width, def.height), (1280, 800));
        assert_eq!(def.quality, QualityPreset::High);
        assert!(!def.quality_overridden);
        assert!(!def.tour);

        let hi_res = LaunchConfig::from_args(["--res", "1920x1129"]);
        assert_eq!((hi_res.width, hi_res.height), (1920, 1129));
        assert_eq!(hi_res.quality, QualityPreset::Balanced);
        assert!(!hi_res.quality_overridden);

        let forced_high = LaunchConfig::from_args(["--res=1920x1129", "--quality", "high"]);
        assert_eq!((forced_high.width, forced_high.height), (1920, 1129));
        assert_eq!(forced_high.quality, QualityPreset::High);
        assert!(forced_high.quality_overridden);

        let forced_perf = LaunchConfig::from_args(["--res", "1920x1129", "--quality=perf", "--tour"]);
        assert_eq!(forced_perf.quality, QualityPreset::Performance);
        assert!(forced_perf.tour);
    }

    #[test]
    fn quality_preset_grass_budgets_scale_monotonically() {
        let hi = QualityPreset::High.grass_budget();
        let bal = QualityPreset::Balanced.grass_budget();
        let perf = QualityPreset::Performance.grass_budget();

        assert_eq!(hi.fescue_density, 1.0);
        assert_eq!(hi.fescue_distance, 1.0);
        assert!(hi.fescue_density > bal.fescue_density && bal.fescue_density > perf.fescue_density);
        assert!(hi.flora_density > bal.flora_density && bal.flora_density > perf.flora_density);
        assert!(hi.fescue_distance > bal.fescue_distance && bal.fescue_distance > perf.fescue_distance);
        assert!(hi.flora_distance > bal.flora_distance && bal.flora_distance > perf.flora_distance);
        assert!(hi.blade_width_mul <= bal.blade_width_mul && bal.blade_width_mul <= perf.blade_width_mul);

        // Render scale stays native at 1280x800 High/Balanced and scales cleanly at 1920x1129.
        assert_eq!(scaled_render_dims(QualityPreset::High, 1280, 800), (1280, 800, 1.0));
        assert_eq!(scaled_render_dims(QualityPreset::High, 1920, 1129), (1920, 1129, 1.0));
        let (bw, bh, bs) = scaled_render_dims(QualityPreset::Balanced, 1920, 1129);
        let (pw, ph, ps) = scaled_render_dims(QualityPreset::Performance, 1920, 1129);
        assert!(bs < 1.0 && ps < bs);
        assert!(bw < 1920 && bh < 1129 && bw % 2 == 0 && bh % 2 == 0);
        assert!(pw < bw && ph < bh && pw % 2 == 0 && ph % 2 == 0);
    }

    #[test]
    fn scenic_tour_stays_on_dry_ground_and_avoids_overlook_trunks() {
        let stops = scenic_waypoints();
        // Known overlook oak & silver birch trunks from woods.rs
        let overlook_trunks = [
            (Vec2::new(-59.0, 28.0), 0.70f32),
            (Vec2::new(-62.0, 23.0), 0.55),
            (Vec2::new(-63.8, 25.4), 0.50),
            (Vec2::new(-55.0, 20.0), 0.45),
            (Vec2::new(-41.0, 43.0), 0.75),
            (Vec2::new(-37.0, 41.0), 0.55),
            (Vec2::new(-37.0, 46.0), 0.45),
            (Vec2::new(-50.0, 8.0), 0.50),
            (Vec2::new(-45.5, 5.5), 0.45),
            (Vec2::new(-33.0, 17.0), 0.40),
        ];

        for i in 0..240 {
            let u = i as f32 / 240.0;
            let (p, _) = sample_scenic_spline(&stops, u);
            let y = terrain_height(p);
            assert!(
                y >= 0.35,
                "scenic path dipped into water at u={u:.3} p={p:?} y={y:.2}"
            );
            let pd = puddle_depth(p, y);
            assert!(
                pd <= 0.03,
                "scenic path walked into deep puddle at u={u:.3} p={p:?} puddle={pd:.3}"
            );
            let bank = (p.x - river_center(p.y)).abs() - river_half_width(p.y);
            assert!(
                bank >= 2.0,
                "scenic path entered river channel at u={u:.3} p={p:?} bank={bank:.2}"
            );
            for &(trunk, radius) in &overlook_trunks {
                let d = p.distance(trunk);
                assert!(
                    d > radius + 1.0,
                    "scenic path clipped trunk {trunk:?} at u={u:.3} p={p:?} d={d:.2}"
                );
            }
        }

        // Verify trunk steering pushes points cleanly outside any arbitrary trunk radius.
        let steered = steer_clear_of_trunks(Vec2::new(0.1, 0.0), &[(Vec2::ZERO, 0.5)]);
        assert!(steered.length() >= 1.34);
    }

    #[test]
    fn hud_hint_fades_after_six_seconds_and_toggles_cleanly() {
        let mut hint = HudHintState::new(false, false);
        assert_eq!(hint.alpha(), 1.0);
        hint.elapsed = 5.4;
        assert!(hint.alpha() > 0.4 && hint.alpha() < 0.6);
        hint.elapsed = 6.1;
        assert_eq!(hint.alpha(), 0.0);
        hint.toggle();
        assert_eq!(hint.alpha(), 1.0);
        hint.toggle();
        assert_eq!(hint.alpha(), 0.0);
    }
}
