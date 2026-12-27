//! Spatial Nature Soundscape for Rolling Downs:
//! - Attaches `SpatialListener::new(0.24)` to `DownsCamera` via `Added<DownsCamera>`.
//! - Four dynamic looping spatial sources using existing `assets/*.ogg` loops:
//!   - River brook (`brook.ogg`): anchored to `(river_center(cam.z), 0.2, cam.z)` with smooth
//!     distance attenuation so the river pans left/right and swells as you walk to the water.
//!   - Meadow wind (`breeze.ogg`): ambient breeze tracking `WindField::strength` and gust swells.
//!   - Woodland canopy (`canopy.ogg`): overhead leaf rustle swelling under/near trees + wind.
//!   - Rain patter (`surf.ogg`): softly fades in with `WeatherState::rain_intensity`.
//! - Automatically muted when `--smoke` is passed; interactive `[M]` toggles mute.

use bevy::prelude::*;

use super::{
    DownsCamera, SceneState, river_center, river_half_width, smoothstep,
    weather::WeatherState,
    wind::WindField,
    woods::Woods,
};

const SHADE_SIZE: i32 = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundChannel {
    Brook,
    Breeze,
    Canopy,
    Rain,
}

#[derive(Component, Clone, Copy, Debug)]
struct SoundEmitter(SoundChannel);

#[derive(Resource, Clone, Debug)]
pub struct SoundscapeState {
    pub muted: bool,
    pub smoke_muted: bool,
    pub master_gain: f32,
}

impl SoundscapeState {
    pub fn from_smoke(smoke: bool) -> Self {
        Self {
            muted: false,
            smoke_muted: smoke,
            master_gain: 1.0,
        }
    }

    pub fn from_args() -> Self {
        Self::from_smoke(std::env::args().any(|a| a == "--smoke"))
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
    }

    pub fn is_audible(&self) -> bool {
        !self.muted && !self.smoke_muted
    }

    pub fn effective_master(&self) -> f32 {
        if self.is_audible() {
            self.master_gain.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// Closest river centerline anchor point `(river_center(cam.z), 0.2, cam.z)`.
#[inline]
pub fn river_anchor(cam_pos: Vec3) -> Vec3 {
    Vec3::new(river_center(cam_pos.z), 0.2, cam_pos.z)
}

/// Smooth spatial distance attenuation `[0..1]` for the river brook based on distance from
/// `cam_pos` to `river_anchor(cam_pos)` relative to the local river half-width.
pub fn river_distance_attenuation(cam_pos: Vec3) -> f32 {
    let anchor = river_anchor(cam_pos);
    let rw = river_half_width(cam_pos.z);
    let dist = cam_pos.distance(anchor);
    let bank_dist = (dist - rw * 0.72).max(0.0);
    let rolloff = 1.0 / (1.0 + (bank_dist / 24.0).powi(2));
    let far_fade = 1.0 - smoothstep(105.0, 165.0, bank_dist);
    (rolloff * far_fade).clamp(0.0, 1.0)
}

/// Computes `(gain, emitter_world_pos)` for the brook loop so stereo panning points toward
/// `river_anchor(cam_pos)` without abrupt L/R flips when wading across the centerline.
pub fn brook_spatial_mix(cam_pos: Vec3) -> (f32, Vec3) {
    let anchor = river_anchor(cam_pos);
    let atten = river_distance_attenuation(cam_pos);
    let delta = anchor - cam_pos;
    let horiz = Vec2::new(delta.x, delta.z);
    let hdist = horiz.length();
    let pan_strength = (hdist / 4.0).min(1.0);
    let dir_xz = horiz.normalize_or_zero() * (0.78 * pan_strength);
    let dy = (delta.y / (hdist + 4.0)).clamp(-0.45, 0.15) - 0.18;
    let emitter_pos = cam_pos + Vec3::new(dir_xz.x, dy, dir_xz.y);
    (atten * 0.62, emitter_pos)
}

/// Sample woodland canopy cover `[0..1]` and horizontal direction toward densest nearby foliage
/// from the 1024x1024 world-wrapped `Woods::shade` map (1 m per texel, B channel = canopy cover).
pub fn sample_canopy_field(pos_xz: Vec2, shade_data: &[u8]) -> (f32, Vec2) {
    let expected = (SHADE_SIZE * SHADE_SIZE * 4) as usize;
    if shade_data.len() != expected {
        return (0.0, Vec2::ZERO);
    }
    let read_cover = |p: Vec2| -> f32 {
        let px = p.x.floor() as i32;
        let pz = p.y.floor() as i32;
        let ix = px.rem_euclid(SHADE_SIZE);
        let iz = pz.rem_euclid(SHADE_SIZE);
        let idx = ((iz * SHADE_SIZE + ix) * 4 + 2) as usize;
        shade_data[idx] as f32 / 255.0
    };

    let center = read_cover(pos_xz);
    let mut sum = center * 2.2;
    let mut weight_total = 2.2f32;
    let mut dir = Vec2::ZERO;

    const DIRS: [Vec2; 8] = [
        Vec2::new(1.0, 0.0),
        Vec2::new(0.7071, 0.7071),
        Vec2::new(0.0, 1.0),
        Vec2::new(-0.7071, 0.7071),
        Vec2::new(-1.0, 0.0),
        Vec2::new(-0.7071, -0.7071),
        Vec2::new(0.0, -1.0),
        Vec2::new(0.7071, -0.7071),
    ];

    for (radius, w) in [(5.0f32, 1.0f32), (11.0f32, 0.55f32)] {
        for d in DIRS {
            let c = read_cover(pos_xz + d * radius);
            sum += c * w;
            weight_total += w;
            dir += d * (c * w);
        }
    }

    // Boost direct overhead canopy while still swelling softly near woodland edges.
    let avg = sum / weight_total;
    let density = (center * 0.55 + avg * 0.95).clamp(0.0, 1.0);
    (density, dir.normalize_or_zero())
}

/// Computes target channel gains `(brook, breeze, canopy, rain)` before master mute gating.
pub fn compute_channel_gains(
    cam_pos: Vec3,
    wind_strength: f32,
    wind_time: f32,
    canopy_density: f32,
    rain_intensity: f32,
) -> (f32, f32, f32, f32) {
    let brook = river_distance_attenuation(cam_pos) * 0.62;

    // Gentle traveling gust swell synced to wind simulation time.
    let gust_swell = 0.78
        + 0.22 * (wind_time * 0.37).sin()
        + 0.12 * (wind_time * 0.83 + 1.1).cos();
    let wind_norm = (wind_strength / 1.2).clamp(0.15, 1.6);
    let open_meadow = 1.0 - canopy_density * 0.55;
    let breeze = (0.14 * wind_norm * gust_swell * open_meadow).clamp(0.0, 0.42);

    let canopy_wind = (0.38 + 0.62 * wind_norm) * (0.85 + 0.15 * (wind_time * 0.51).sin());
    let canopy = (canopy_density * canopy_wind * 0.34).clamp(0.0, 0.45);

    let rain_clamped = rain_intensity.clamp(0.0, 1.0);
    let rain_leaf_boost = 1.0 + canopy_density * 0.25;
    let rain = if rain_clamped <= 0.001 {
        0.0
    } else {
        (rain_clamped.powf(0.85) * 0.32 * rain_leaf_boost).clamp(0.0, 0.45)
    };

    (brook, breeze, canopy, rain)
}

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SoundscapeState::from_args())
            .add_systems(Startup, setup_soundscape.after(super::setup))
            .add_systems(
                Update,
                (attach_listener, update_soundscape)
                    .chain()
                    .after(super::woods::update),
            );
    }
}

fn attach_listener(mut commands: Commands, added_cam: Query<Entity, Added<DownsCamera>>) {
    for entity in &added_cam {
        commands.entity(entity).insert(SpatialListener::new(0.24));
    }
}

fn setup_soundscape(mut commands: Commands, assets: Res<AssetServer>) {
    let sources = [
        (SoundChannel::Brook, "brook.ogg", "Brook Audio"),
        (SoundChannel::Breeze, "breeze.ogg", "Meadow Breeze Audio"),
        (SoundChannel::Canopy, "canopy.ogg", "Canopy Rustle Audio"),
        (SoundChannel::Rain, "surf.ogg", "Rain Patter Audio"),
    ];
    for (channel, path, label) in sources {
        commands.spawn((
            Name::new(label),
            SoundEmitter(channel),
            AudioPlayer::new(assets.load(path)),
            PlaybackSettings::LOOP
                .with_spatial(true)
                .with_volume(bevy::audio::Volume::Linear(0.0)),
            Transform::default(),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn update_soundscape(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<SceneState>,
    menu: Res<super::menu::MenuState>,
    wind: Res<WindField>,
    weather: Res<WeatherState>,
    woods: Res<Woods>,
    images: Res<Assets<Image>>,
    mut audio_state: ResMut<SoundscapeState>,
    cam: Single<&Transform, With<DownsCamera>>,
    mut emitters: Query<
        (&SoundEmitter, &mut Transform, Option<&mut SpatialAudioSink>),
        Without<DownsCamera>,
    >,
) {
    if state.smoke {
        audio_state.smoke_muted = true;
    } else if !menu.is_open() && keys.just_pressed(KeyCode::KeyM) {
        audio_state.toggle_mute();
    }

    if audio_state.smoke_muted {
        for (_, _, sink) in &mut emitters {
            if let Some(mut sink) = sink {
                sink.set_volume(bevy::audio::Volume::Linear(0.0));
                if !sink.is_paused() {
                    sink.pause();
                }
            }
        }
        return;
    }

    let dt = time.delta_secs().min(0.05);
    let cam_pos = cam.translation;
    let wind_eff = wind.strength * weather.wind_boost();
    let (canopy_density, canopy_dir) = images
        .get(&woods.shade)
        .and_then(|im| im.data.as_deref())
        .map(|data| sample_canopy_field(cam_pos.xz(), data))
        .unwrap_or((0.0, Vec2::ZERO));

    let (brook_g, breeze_g, canopy_g, rain_g) = compute_channel_gains(
        cam_pos,
        wind_eff,
        wind.time,
        canopy_density,
        weather.rain_intensity,
    );
    let (_, brook_pos) = brook_spatial_mix(cam_pos);

    let t = wind.time;
    let breeze_angle = wind.main_dir.y.atan2(wind.main_dir.x) + (t * 0.14).sin() * 0.65;
    let breeze_pos = cam_pos
        + Vec3::new(
            breeze_angle.cos() * 0.72,
            0.46,
            breeze_angle.sin() * 0.72,
        );
    let canopy_pos = cam_pos
        + Vec3::new(
            canopy_dir.x * 0.58,
            0.78,
            canopy_dir.y * 0.58,
        );
    let rain_pos = cam_pos
        + Vec3::new(
            (t * 0.19).sin() * 0.35,
            0.88,
            (t * 0.17).cos() * 0.35,
        );

    let master = audio_state.effective_master();
    let pos_lerp = (dt * 12.0).min(1.0);
    let vol_lerp = (dt * 4.5).min(1.0);

    for (emitter, mut tr, sink) in &mut emitters {
        let (target_pos, raw_gain) = match emitter.0 {
            SoundChannel::Brook => (brook_pos, brook_g),
            SoundChannel::Breeze => (breeze_pos, breeze_g),
            SoundChannel::Canopy => (canopy_pos, canopy_g),
            SoundChannel::Rain => (rain_pos, rain_g),
        };

        tr.translation = if tr.translation.distance_squared(target_pos) > 9.0 {
            target_pos
        } else {
            tr.translation.lerp(target_pos, pos_lerp)
        };

        if let Some(mut sink) = sink {
            let target_gain = raw_gain * master;
            let prev = sink.volume().to_linear();
            let next_gain = prev + (target_gain - prev) * vol_lerp;
            sink.set_volume(bevy::audio::Volume::Linear(next_gain.clamp(0.0, 1.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn river_anchor_matches_centerline_and_attenuates_with_distance() {
        let z = -12.0;
        let rx = river_center(z);
        let rw = river_half_width(z);

        let anchor = river_anchor(Vec3::new(rx - 30.0, 8.0, z));
        assert!((anchor.x - rx).abs() < 1e-5);
        assert!((anchor.y - 0.2).abs() < 1e-5);
        assert!((anchor.z - z).abs() < 1e-5);

        let at_water = river_distance_attenuation(Vec3::new(rx, 1.6, z));
        let on_bank = river_distance_attenuation(Vec3::new(rx + rw + 4.0, 2.0, z));
        let mid_slope = river_distance_attenuation(Vec3::new(rx + rw + 36.0, 12.0, z));
        let far_ridge = river_distance_attenuation(Vec3::new(rx + rw + 180.0, 28.0, z));

        assert!(at_water > 0.95, "expected near-full gain at water, got {at_water}");
        assert!(on_bank > 0.65 && on_bank <= at_water, "on_bank={on_bank}");
        assert!(mid_slope > 0.05 && mid_slope < on_bank, "mid_slope={mid_slope}");
        assert!(far_ridge < 0.001, "far_ridge={far_ridge}");

        // Spatial mix pans left/right consistently depending on which bank the listener stands on.
        let left_cam = Vec3::new(rx - rw - 10.0, 2.0, z);
        let right_cam = Vec3::new(rx + rw + 10.0, 2.0, z);
        let (_, left_emit) = brook_spatial_mix(left_cam);
        let (_, right_emit) = brook_spatial_mix(right_cam);
        assert!(left_emit.x > left_cam.x, "river should pan +X from west bank");
        assert!(right_emit.x < right_cam.x, "river should pan -X from east bank");
    }

    #[test]
    fn mute_and_smoke_gating_silence_soundscape() {
        let mut live = SoundscapeState::from_smoke(false);
        assert!(live.is_audible());
        assert!((live.effective_master() - 1.0).abs() < 1e-6);

        live.toggle_mute();
        assert!(!live.is_audible());
        assert_eq!(live.effective_master(), 0.0);

        live.toggle_mute();
        assert!(live.is_audible());
        assert!((live.effective_master() - 1.0).abs() < 1e-6);

        let mut smoke = SoundscapeState::from_smoke(true);
        assert!(!smoke.is_audible());
        assert_eq!(smoke.effective_master(), 0.0);

        // Smoke gating stays silent even if toggle_mute is invoked.
        smoke.toggle_mute();
        assert_eq!(smoke.effective_master(), 0.0);
        smoke.toggle_mute();
        assert_eq!(smoke.effective_master(), 0.0);
    }

    #[test]
    fn rain_and_canopy_gains_respond_to_environment() {
        let cam = Vec3::new(-58.0, 20.0, 42.0);
        let (_, breeze_calm, canopy_open, rain_dry) = compute_channel_gains(cam, 0.4, 1.0, 0.0, 0.0);
        let (_, breeze_gale, canopy_woods, rain_heavy) =
            compute_channel_gains(cam, 1.6, 1.0, 0.85, 0.9);

        assert_eq!(rain_dry, 0.0);
        assert!(rain_heavy > 0.25, "expected audible rain patter, got {rain_heavy}");
        assert_eq!(canopy_open, 0.0);
        assert!(canopy_woods > 0.2, "expected woodland canopy rustle, got {canopy_woods}");
        assert!(breeze_gale > breeze_calm * 0.5);
    }
}
