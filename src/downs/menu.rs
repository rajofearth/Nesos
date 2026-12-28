//! Minimal, sculpted liquid-glass settings & pause sheet for Nēsos.
//! Built with `batuhankarasakal/Skills` craft principles:
//! - Single floating glass surface leaving 60%+ of the live island unobstructed (never glass on glass)
//! - Concentric radii (`18px` outer -> `10px` rail -> `7px` active fill) and 1px blended white strokes
//! - Consistent Sentence case everywhere, true typographic `×`, `−`, `°`, and front-loaded micro-copy
//! - Disabled controls explain why (`Windowed only`), immediate live feedback, zero CLI flags needed.

use std::path::PathBuf;

use bevy::{
    prelude::*,
    sprite::{BorderRect, SliceScaleMode, TextureSlicer},
    window::{CursorGrabMode, CursorOptions, MonitorSelection, PresentMode, WindowMode},
};

use super::{
    DownsCamera, HudStatusPill, PHASE_DUSK, PHASE_MORNING, PHASE_NIGHT, PHASE_SUNSET, SceneState,
    audio::SoundscapeState,
    coast, fauna, grove_view,
    menu_art::UiArt,
    overlook_view,
    player::{TorchMode, View as PlayerView},
    quality::{AntiAliasing, HudHintState, LaunchConfig, QualityPreset, QualityState, ScenicTour},
    river_bank_view,
    weather::{WeatherPreset, WeatherState},
    wide_ridge_view,
    wind::WindField,
    woodland_floor,
};

pub const RESOLUTIONS: [(u32, u32, &str); 4] = [
    (1280, 800, "1280×800"),
    (1600, 900, "1600×900"),
    (1920, 1080, "1920×1080"),
    (2560, 1440, "2560×1440"),
];

pub const FOV_STEPS: [f32; 7] = [55.0, 60.0, 62.0, 68.0, 74.0, 80.0, 85.0];
pub const SENS_STEPS: [(f32, &str); 3] = [(0.0014, "Slow"), (0.0024, "Normal"), (0.0038, "Fast")];

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuTab {
    Video,
    World,
    Controls,
}

impl MenuTab {
    pub const ALL: [Self; 3] = [Self::Video, Self::World, Self::Controls];

    pub fn label(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::World => "World",
            Self::Controls => "Controls",
        }
    }

    pub fn step(self, dir: isize) -> Self {
        let idx = Self::ALL.iter().position(|&t| t == self).unwrap_or(0) as isize;
        let next = (idx + dir).rem_euclid(Self::ALL.len() as isize) as usize;
        Self::ALL[next]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudMode {
    Minimal,
    Detailed,
    Off,
}

impl HudMode {
    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Detailed,
            2 => Self::Off,
            _ => Self::Minimal,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Minimal => 0,
            Self::Detailed => 1,
            Self::Off => 2,
        }
    }
}

/// Persistent user settings saved under `%LOCALAPPDATA%\Nesos\downs-settings.txt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedSettings {
    pub fullscreen: bool,
    pub res_idx: usize,
    pub quality: QualityPreset,
    pub aa: AntiAliasing,
    pub fov_idx: usize, // 0..=6 (default 2 = 62°)
    pub vsync: bool,
    pub volume_idx: usize, // 0..=4 (0%, 25%, 50%, 75%, 100%)
    pub hud_idx: usize,    // 0=Minimal, 1=Detailed, 2=Off
    pub sens_idx: usize,   // 0=Slow, 1=Normal, 2=Fast
    pub third_person: bool,
}

impl Default for SavedSettings {
    fn default() -> Self {
        Self {
            fullscreen: false,
            res_idx: 0,
            quality: if cfg!(target_arch = "wasm32") {
                QualityPreset::Performance
            } else {
                QualityPreset::High
            },
            aa: AntiAliasing::Fxaa,
            fov_idx: 2,
            vsync: cfg!(target_arch = "wasm32"),
            volume_idx: 4,
            hud_idx: 0,
            sens_idx: 1,
            third_person: false,
        }
    }
}

impl SavedSettings {
    pub fn resolution(self) -> (u32, u32) {
        let (w, h, _) = RESOLUTIONS[self.res_idx.min(RESOLUTIONS.len() - 1)];
        (w, h)
    }

    pub fn res_idx_for(w: u32, h: u32) -> usize {
        RESOLUTIONS
            .iter()
            .position(|&(rw, rh, _)| rw == w && rh == h)
            .unwrap_or(0)
    }

    pub fn fov_degrees(self) -> f32 {
        FOV_STEPS[self.fov_idx.min(FOV_STEPS.len() - 1)]
    }

    pub fn serialize(self) -> String {
        let q = match self.quality {
            QualityPreset::High => "high",
            QualityPreset::Balanced => "balanced",
            QualityPreset::Performance => "perf",
        };
        let aa = match self.aa {
            AntiAliasing::Fxaa => "fxaa",
            AntiAliasing::Msaa4 => "msaa4",
            AntiAliasing::Taa => "taa",
            AntiAliasing::Off => "off",
        };
        format!(
            "fullscreen={}\nres={}\nquality={q}\naa={aa}\nfov={}\nvsync={}\nvolume={}\nhud={}\nsens={}\nthird={}\n",
            self.fullscreen as u8,
            self.res_idx,
            self.fov_idx,
            self.vsync as u8,
            self.volume_idx,
            self.hud_idx,
            self.sens_idx,
            self.third_person as u8,
        )
    }

    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match k.trim() {
                "fullscreen" => s.fullscreen = v == "1" || v.eq_ignore_ascii_case("true"),
                "res" => {
                    if let Ok(n) = v.parse::<usize>() {
                        s.res_idx = n.min(RESOLUTIONS.len() - 1);
                    }
                }
                "quality" => {
                    if let Some(q) = QualityPreset::parse(v) {
                        s.quality = q;
                    }
                }
                "aa" => {
                    if let Some(a) = AntiAliasing::parse(v) {
                        s.aa = a;
                    }
                }
                "fov" => {
                    if let Ok(n) = v.parse::<usize>() {
                        s.fov_idx = n.min(FOV_STEPS.len() - 1);
                    }
                }
                "vsync" => s.vsync = v == "1" || v.eq_ignore_ascii_case("true"),
                "volume" => {
                    if let Ok(n) = v.parse::<usize>() {
                        s.volume_idx = n.min(4);
                    }
                }
                "hud" => {
                    if let Ok(n) = v.parse::<usize>() {
                        s.hud_idx = n.min(2);
                    }
                }
                "sens" => {
                    if let Ok(n) = v.parse::<usize>() {
                        s.sens_idx = n.min(SENS_STEPS.len() - 1);
                    }
                }
                "third" => s.third_person = v == "1" || v.eq_ignore_ascii_case("true"),
                _ => {}
            }
        }
        s
    }

    pub fn path() -> PathBuf {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("Nesos").join("downs-settings.txt");
        }
        PathBuf::from("downs-settings.txt")
    }

    pub fn load_from_disk() -> Self {
        if cfg!(target_arch = "wasm32") {
            return Self::default();
        }
        std::fs::read_to_string(Self::path())
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }

    pub fn save_to_disk(self) {
        if cfg!(target_arch = "wasm32") {
            return;
        }
        let path = Self::path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = std::fs::write(&path, self.serialize()) {
            warn!("Could not save settings to {}: {e}", path.display());
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowId {
    // Video
    Fullscreen,
    Resolution,
    Quality,
    AntiAliasing,
    FieldOfView,
    VSync,
    Sound,
    MouseSpeed,
    Hud,
    // World
    Location,
    Camera,
    FreeFly,
    ScenicWalk,
    Torch,
    TimeOfDay,
    Weather,
    Wind,
    JumpTo,
}

impl RowId {
    fn rows_for(tab: MenuTab) -> &'static [Self] {
        match tab {
            MenuTab::Video => &[
                #[cfg(not(target_arch = "wasm32"))]
                Self::Fullscreen,
                #[cfg(not(target_arch = "wasm32"))]
                Self::Resolution,
                Self::Quality,
                Self::AntiAliasing,
                Self::FieldOfView,
                #[cfg(not(target_arch = "wasm32"))]
                Self::VSync,
                Self::Sound,
                Self::MouseSpeed,
                Self::Hud,
            ],
            MenuTab::World => &[
                Self::Location,
                Self::Camera,
                Self::FreeFly,
                Self::ScenicWalk,
                Self::Torch,
                Self::TimeOfDay,
                Self::Weather,
                Self::Wind,
                Self::JumpTo,
            ],
            MenuTab::Controls => &[],
        }
    }

    fn note(self, fullscreen: bool) -> &'static str {
        match self {
            Self::Fullscreen => "Borderless fullscreen fills your monitor; press F11 anytime.",
            Self::Resolution if fullscreen => "Turn off fullscreen to choose a window size.",
            Self::Resolution => "Window dimensions applied immediately.",
            Self::Quality => "Adjusts grass density and 3D render scale on wide monitors.",
            Self::AntiAliasing => "FXAA keeps moving grass sharp; 4× MSAA suits desktop GPUs.",
            Self::FieldOfView => "Wider view shows more of the valley and hills (55°–85°).",
            Self::VSync => "Off runs uncapped; On syncs frames to your monitor refresh.",
            Self::Sound => "Master volume for brook, wind, canopy, and rain.",
            Self::MouseSpeed => "Look turn speed while exploring.",
            Self::Hud => "Minimal shows a quiet FPS pill; Off hides everything.",
            Self::Location => "Jump straight to Meadow, River, or southern Coast (or press 6).",
            Self::Camera => "Switch between first-person and over-the-shoulder view (V).",
            Self::FreeFly => "Fly anywhere across the island and mountains (F3 / N, Space up, Ctrl down).",
            Self::ScenicWalk => "Gentle hands-free valley loop; move or look to take over.",
            Self::Torch => "Auto lights the handheld torch at dusk and night (F).",
            Self::TimeOfDay => "Auto cycles morning to starry night; pick a phase to hold it.",
            Self::Weather => "Auto drifts through clear, overcast, rain, and valley mist.",
            Self::Wind => "Auto swells with approaching fronts; pick a preset to hold it.",
            Self::JumpTo => "Move directly to another spot on the island.",
        }
    }
}

#[derive(Resource)]
pub struct MenuState {
    pub open: bool,
    pub tab: MenuTab,
    pub focus_idx: usize,
    pub settings: SavedSettings,
    pub applied_aa: AntiAliasing,
    pub time_idx: usize,
    pub weather_idx: usize,
    pub wind_idx: usize,
    pub location_idx: usize,
    pub viewpoint_idx: usize,
    pub torch_idx: usize,
    pub tour_on: bool,
    pub fly_on: bool,
    pub pending_teleport: Option<usize>,
    pub pending_time_apply: bool,
    pub pending_weather_apply: bool,
    pub pending_wind_apply: bool,
    pub pending_tour_toggle: Option<bool>,
    pub pending_fly_toggle: Option<bool>,
    pub pending_view_toggle: Option<bool>,
    pub pending_torch_mode: Option<TorchMode>,
    pub smoke: bool,
    pub dirty_save: bool,
}

impl MenuState {
    pub fn from_launch(launch: &LaunchConfig, smoke: bool) -> Self {
        let mut settings = if smoke {
            SavedSettings::default()
        } else {
            SavedSettings::load_from_disk()
        };
        if launch.res_overridden {
            settings.res_idx = SavedSettings::res_idx_for(launch.width, launch.height);
            settings.fullscreen = false;
        }
        if launch.quality_overridden {
            settings.quality = launch.quality;
        }
        if launch.aa_overridden {
            settings.aa = launch.aa;
        }
        if launch.clean {
            settings.hud_idx = HudMode::Off.index();
        }
        if std::env::args().any(|a| a == "--third") {
            settings.third_person = true;
        }

        let time_idx = if std::env::args().any(|a| a == "--night") {
            4
        } else if std::env::args().any(|a| a == "--dusk") {
            3
        } else if std::env::args().any(|a| a == "--sunset") {
            2
        } else {
            0
        };
        let weather_idx = if std::env::args().any(|a| a == "--rain") {
            3
        } else if std::env::args().any(|a| a == "--overcast") {
            2
        } else {
            0
        };

        let location_idx = if std::env::args().any(|a| a == "--coast" || a == "--coast-aerial") {
            2
        } else if std::env::args().any(|a| a == "--river") {
            1
        } else {
            0
        };

        Self {
            open: false,
            tab: MenuTab::Video,
            focus_idx: 0,
            settings,
            applied_aa: launch.aa,
            time_idx,
            weather_idx,
            wind_idx: 0,
            location_idx,
            viewpoint_idx: match location_idx {
                2 if std::env::args().any(|a| a == "--coast-aerial") => 7,
                2 => 6,
                1 => 1,
                _ => 0,
            },
            torch_idx: 0,
            tour_on: launch.tour,
            fly_on: false,
            pending_teleport: None,
            pending_time_apply: false,
            pending_weather_apply: false,
            pending_wind_apply: false,
            pending_tour_toggle: None,
            pending_fly_toggle: None,
            pending_view_toggle: None,
            pending_torch_mode: None,
            smoke,
            dirty_save: false,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn mouse_sensitivity(&self) -> f32 {
        SENS_STEPS[self.settings.sens_idx.min(SENS_STEPS.len() - 1)].0
    }

    pub fn hud_mode(&self) -> HudMode {
        HudMode::from_index(self.settings.hud_idx)
    }

    pub fn audio_gain(&self) -> f32 {
        let base = self.settings.volume_idx.min(4) as f32 * 0.25;
        if self.open { base * 0.18 } else { base }
    }

    fn focused_row(&self) -> Option<RowId> {
        let rows = RowId::rows_for(self.tab);
        rows.get(self.focus_idx.min(rows.len().saturating_sub(1)))
            .copied()
    }

    fn row_value_idx(&self, row: RowId) -> usize {
        match row {
            RowId::Fullscreen => self.settings.fullscreen as usize,
            RowId::Resolution => self.settings.res_idx,
            RowId::Quality => match self.settings.quality {
                QualityPreset::High => 0,
                QualityPreset::Balanced => 1,
                QualityPreset::Performance => 2,
            },
            RowId::AntiAliasing => match self.settings.aa {
                AntiAliasing::Fxaa => 0,
                AntiAliasing::Msaa4 => 1,
                AntiAliasing::Taa => 2,
                AntiAliasing::Off => 3,
            },
            RowId::FieldOfView => self.settings.fov_idx,
            RowId::VSync => self.settings.vsync as usize,
            RowId::Sound => self.settings.volume_idx,
            RowId::MouseSpeed => self.settings.sens_idx,
            RowId::Hud => self.settings.hud_idx,
            RowId::Location => self.location_idx,
            RowId::Camera => self.settings.third_person as usize,
            RowId::FreeFly => self.fly_on as usize,
            RowId::ScenicWalk => self.tour_on as usize,
            RowId::Torch => self.torch_idx,
            RowId::TimeOfDay => self.time_idx,
            RowId::Weather => self.weather_idx,
            RowId::Wind => self.wind_idx,
            RowId::JumpTo => self.viewpoint_idx,
        }
    }

    fn row_value_label(&self, row: RowId) -> String {
        match row {
            RowId::Resolution => {
                if self.settings.fullscreen {
                    "Windowed only".into()
                } else {
                    RESOLUTIONS[self.settings.res_idx.min(3)].2.into()
                }
            }
            RowId::FieldOfView => format!("{:.0}°", self.settings.fov_degrees()),
            RowId::Sound => {
                if self.settings.volume_idx == 0 {
                    "Muted".into()
                } else {
                    format!("{}%", self.settings.volume_idx * 25)
                }
            }
            RowId::TimeOfDay => ["Auto", "Morning", "Sunset", "Dusk", "Night"][self.time_idx.min(4)]
                .into(),
            RowId::Weather => ["Auto", "Clear", "Overcast", "Rain"][self.weather_idx.min(3)].into(),
            RowId::Wind => ["Auto", "Gentle", "Breezy", "Storm"][self.wind_idx.min(3)].into(),
            RowId::JumpTo => [
                "Overlook",
                "River",
                "Meadow",
                "Grove",
                "Woodland",
                "Wildlife",
                "Coast",
                "Coast overlook",
            ][self.viewpoint_idx.min(7)]
                .into(),
            _ => String::new(),
        }
    }

    fn row_choice_count(row: RowId) -> usize {
        match row {
            RowId::Fullscreen | RowId::VSync | RowId::Camera | RowId::FreeFly | RowId::ScenicWalk => 2,
            RowId::Quality | RowId::MouseSpeed | RowId::Hud | RowId::Torch | RowId::Location => 3,
            RowId::Resolution | RowId::AntiAliasing | RowId::Weather | RowId::Wind => 4,
            RowId::TimeOfDay | RowId::Sound => 5,
            RowId::JumpTo => 8,
            RowId::FieldOfView => FOV_STEPS.len(),
        }
    }

    fn set_row_value(&mut self, row: RowId, val: usize) {
        match row {
            RowId::Fullscreen => {
                self.settings.fullscreen = val == 1;
                self.dirty_save = true;
            }
            RowId::Resolution => {
                if !self.settings.fullscreen {
                    self.settings.res_idx = val.min(RESOLUTIONS.len() - 1);
                    self.dirty_save = true;
                }
            }
            RowId::Quality => {
                self.settings.quality = match val {
                    1 => QualityPreset::Balanced,
                    2 => QualityPreset::Performance,
                    _ => QualityPreset::High,
                };
                self.dirty_save = true;
            }
            RowId::AntiAliasing => {
                self.settings.aa = match val {
                    1 => AntiAliasing::Msaa4,
                    2 => AntiAliasing::Taa,
                    3 => AntiAliasing::Off,
                    _ => AntiAliasing::Fxaa,
                };
                self.dirty_save = true;
            }
            RowId::FieldOfView => {
                self.settings.fov_idx = val.min(FOV_STEPS.len() - 1);
                self.dirty_save = true;
            }
            RowId::VSync => {
                self.settings.vsync = val == 1;
                self.dirty_save = true;
            }
            RowId::Sound => {
                self.settings.volume_idx = val.min(4);
                self.dirty_save = true;
            }
            RowId::MouseSpeed => {
                self.settings.sens_idx = val.min(SENS_STEPS.len() - 1);
                self.dirty_save = true;
            }
            RowId::Hud => {
                self.settings.hud_idx = val.min(2);
                self.dirty_save = true;
            }
            RowId::Location => {
                self.location_idx = val.min(2);
                let vp = match self.location_idx {
                    1 => 1, // River
                    2 => 6, // Coast
                    _ => 0, // Meadow (overlook)
                };
                self.viewpoint_idx = vp;
                self.pending_teleport = Some(vp);
            }
            RowId::Camera => {
                let third = val == 1;
                self.settings.third_person = third;
                self.pending_view_toggle = Some(third);
                self.dirty_save = true;
            }
            RowId::FreeFly => {
                self.fly_on = val == 1;
                self.pending_fly_toggle = Some(self.fly_on);
            }
            RowId::ScenicWalk => {
                self.tour_on = val == 1;
                self.pending_tour_toggle = Some(self.tour_on);
            }
            RowId::Torch => {
                self.torch_idx = val.min(2);
                self.pending_torch_mode = Some(match self.torch_idx {
                    1 => TorchMode::On,
                    2 => TorchMode::Off,
                    _ => TorchMode::Auto,
                });
            }
            RowId::TimeOfDay => {
                self.time_idx = val.min(4);
                self.pending_time_apply = true;
            }
            RowId::Weather => {
                self.weather_idx = val.min(3);
                self.pending_weather_apply = true;
            }
            RowId::Wind => {
                self.wind_idx = val.min(3);
                self.pending_wind_apply = true;
            }
            RowId::JumpTo => {
                self.viewpoint_idx = val.min(7);
                self.location_idx = match self.viewpoint_idx {
                    1 => 1,
                    6 | 7 => 2,
                    _ => 0,
                };
                self.pending_teleport = Some(self.viewpoint_idx);
            }
        }
    }

    fn step_row(&mut self, row: RowId, dir: isize) {
        let count = Self::row_choice_count(row);
        if matches!(row, RowId::FieldOfView | RowId::Sound) {
            let cur = self.row_value_idx(row) as isize;
            let next = (cur + dir).clamp(0, count as isize - 1) as usize;
            self.set_row_value(row, next);
        } else {
            let cur = self.row_value_idx(row) as isize;
            let next = (cur + dir).rem_euclid(count as isize) as usize;
            self.set_row_value(row, next);
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Action {
    Tab(MenuTab),
    Resume,
    Reset,
    Quit,
    RowStep(RowId, isize),
    RowSet(RowId, usize),
}

#[derive(Component, Clone, Copy)]
struct RowFocus {
    tab: MenuTab,
    index: usize,
}

#[derive(Component)]
struct MenuOverlay;

#[derive(Component)]
struct TabPane(MenuTab);

#[derive(Component)]
struct TabPill(MenuTab);

#[derive(Component)]
struct TabPillText(MenuTab);

#[derive(Component)]
struct RowBg {
    tab: MenuTab,
    index: usize,
}

#[derive(Component)]
struct RowLabel {
    tab: MenuTab,
    index: usize,
    row: RowId,
}

#[derive(Component)]
struct SegBtn {
    row: RowId,
    choice: usize,
}

#[derive(Component)]
struct SegBtnText {
    row: RowId,
    choice: usize,
}

#[derive(Component)]
struct ToggleTrack(RowId);

#[derive(Component)]
struct ToggleKnob(RowId);

#[derive(Component)]
struct SliderFill(RowId);

#[derive(Component)]
struct ValueLabel(RowId);

#[derive(Component)]
struct FooterNote;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_ui.after(super::setup))
            .add_systems(
                Update,
                (menu_input, apply_menu_changes, sync_menu_visuals)
                    .chain()
                    .before(super::control),
            );
    }
}

// Quiet, neutral luminous liquid-glass tokens (zero neon, zero decorative bloat)
const TEXT_PRIMARY: Color = Color::srgba(1.0, 1.0, 1.0, 0.94);
const TEXT_SECONDARY: Color = Color::srgba(1.0, 1.0, 1.0, 0.56);
const TEXT_DISABLED: Color = Color::srgba(1.0, 1.0, 1.0, 0.30);
const TEXT_ON_FILL: Color = Color::srgb(0.06, 0.07, 0.08);
const FILL_ACTIVE: Color = Color::srgba(1.0, 1.0, 1.0, 0.92);
const FILL_RAIL: Color = Color::srgba(1.0, 1.0, 1.0, 0.065);
const FILL_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.075);
const STROKE_SUBTLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.11);

fn row_shell(
    parent: &mut ChildSpawnerCommands,
    art: &UiArt,
    tab: MenuTab,
    index: usize,
    row: RowId,
    label: &str,
    right: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn((
            Button,
            Action::RowStep(row, 1),
            RowFocus { tab, index },
            RowBg { tab, index },
            Node {
                width: percent(100),
                height: px(38),
                padding: UiRect::horizontal(px(10)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            BackgroundColor(Color::NONE),
            BorderRadius::all(px(9)),
        ))
        .with_children(|r| {
            r.spawn((
                RowLabel { tab, index, row },
                Text::new(label),
                TextFont {
                    font: art.font_regular.clone(),
                    font_size: 13.5,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
            r.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(6),
                ..default()
            })
            .with_children(right);
        });
}

fn spawn_toggle_row(
    parent: &mut ChildSpawnerCommands,
    art: &UiArt,
    tab: MenuTab,
    index: usize,
    row: RowId,
    label: &str,
) {
    row_shell(parent, art, tab, index, row, label, |ctrl| {
        ctrl.spawn((
            ToggleTrack(row),
            Node {
                width: px(38),
                height: px(22),
                padding: UiRect::horizontal(px(3)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(FILL_RAIL),
            BorderColor::all(STROKE_SUBTLE),
            BorderRadius::all(px(11)),
        ))
        .with_children(|track| {
            track.spawn((
                ToggleKnob(row),
                Node {
                    width: px(15),
                    height: px(15),
                    ..default()
                },
                BackgroundColor(TEXT_PRIMARY),
                BorderRadius::all(px(8)),
            ));
        });
    });
}

fn spawn_segmented_row(
    parent: &mut ChildSpawnerCommands,
    art: &UiArt,
    tab: MenuTab,
    index: usize,
    row: RowId,
    label: &str,
    choices: &[&str],
) {
    row_shell(parent, art, tab, index, row, label, |ctrl| {
        // One quiet recessed rail (radius 8px) with solid active fill (radius 6px) — never glass on glass.
        ctrl.spawn((
            Node {
                padding: px(2).all(),
                align_items: AlignItems::Center,
                column_gap: px(2),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(FILL_RAIL),
            BorderColor::all(STROKE_SUBTLE),
            BorderRadius::all(px(8)),
        ))
        .with_children(|rail| {
            for (c_idx, text) in choices.iter().enumerate() {
                rail.spawn((
                    Button,
                    Action::RowSet(row, c_idx),
                    RowFocus { tab, index },
                    SegBtn { row, choice: c_idx },
                    Node {
                        height: px(23),
                        padding: UiRect::horizontal(px(9)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                    BorderRadius::all(px(6)),
                ))
                .with_children(|btn| {
                    btn.spawn((
                        SegBtnText { row, choice: c_idx },
                        Text::new(*text),
                        TextFont {
                            font: art.font_medium.clone(),
                            font_size: 11.5,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                });
            }
        });
    });
}

fn spawn_stepper_row(
    parent: &mut ChildSpawnerCommands,
    art: &UiArt,
    tab: MenuTab,
    index: usize,
    row: RowId,
    label: &str,
) {
    row_shell(parent, art, tab, index, row, label, |ctrl| {
        ctrl.spawn((
            Button,
            Action::RowStep(row, -1),
            RowFocus { tab, index },
            Node {
                width: px(24),
                height: px(24),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(FILL_RAIL),
            BorderRadius::all(px(6)),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new("‹"),
                TextFont {
                    font: art.font_medium.clone(),
                    font_size: 14.,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
        });

        ctrl.spawn(Node {
            min_width: px(104),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|center| {
            center.spawn((
                ValueLabel(row),
                Text::new(""),
                TextFont {
                    font: art.font_medium.clone(),
                    font_size: 12.5,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
        });

        ctrl.spawn((
            Button,
            Action::RowStep(row, 1),
            RowFocus { tab, index },
            Node {
                width: px(24),
                height: px(24),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(FILL_RAIL),
            BorderRadius::all(px(6)),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new("›"),
                TextFont {
                    font: art.font_medium.clone(),
                    font_size: 14.,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
        });
    });
}

fn spawn_slider_row(
    parent: &mut ChildSpawnerCommands,
    art: &UiArt,
    tab: MenuTab,
    index: usize,
    row: RowId,
    label: &str,
) {
    row_shell(parent, art, tab, index, row, label, |ctrl| {
        // True minus sign (U+2212) per typography-details
        ctrl.spawn((
            Button,
            Action::RowStep(row, -1),
            RowFocus { tab, index },
            Node {
                width: px(22),
                height: px(22),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(FILL_RAIL),
            BorderRadius::all(px(6)),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new("−"),
                TextFont {
                    font: art.font_medium.clone(),
                    font_size: 13.,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
        });

        // Sleek continuous track
        ctrl.spawn((
            Node {
                width: px(108),
                height: px(6),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.14)),
            BorderRadius::all(px(3)),
        ))
        .with_children(|track| {
            track.spawn((
                SliderFill(row),
                Node {
                    width: percent(50),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(FILL_ACTIVE),
                BorderRadius::all(px(3)),
            ));
        });

        ctrl.spawn((
            Button,
            Action::RowStep(row, 1),
            RowFocus { tab, index },
            Node {
                width: px(22),
                height: px(22),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(FILL_RAIL),
            BorderRadius::all(px(6)),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new("+"),
                TextFont {
                    font: art.font_medium.clone(),
                    font_size: 13.,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
        });

        ctrl.spawn((
            ValueLabel(row),
            Text::new(""),
            TextFont {
                font: art.font_medium.clone(),
                font_size: 12.,
                ..default()
            },
            TextColor(TEXT_PRIMARY),
            Node {
                min_width: px(42),
                margin: UiRect::left(px(4)),
                ..default()
            },
        ));
    });
}

fn control_row(parent: &mut ChildSpawnerCommands, art: &UiArt, label: &str, key: &str) {
    parent
        .spawn(Node {
            width: percent(100),
            height: px(31),
            padding: UiRect::horizontal(px(10)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont {
                    font: art.font_regular.clone(),
                    font_size: 13.,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
            row.spawn((
                Node {
                    height: px(22),
                    padding: UiRect::horizontal(px(8)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(FILL_RAIL),
                BorderColor::all(STROKE_SUBTLE),
                BorderRadius::all(px(6)),
            ))
            .with_children(|cap| {
                cap.spawn((
                    Text::new(key),
                    TextFont {
                        font: art.font_medium.clone(),
                        font_size: 11.,
                        ..default()
                    },
                    TextColor(TEXT_SECONDARY),
                ));
            });
        });
}

fn setup_ui(
    mut commands: Commands,
    launch: Res<LaunchConfig>,
    state: Res<SceneState>,
    mut fonts: ResMut<Assets<Font>>,
    mut images: ResMut<Assets<Image>>,
) {
    let art = UiArt::build(&mut fonts, &mut images);
    let menu = MenuState::from_launch(&launch, state.smoke);

    // Single sleek floating liquid-glass sheet anchored on the left — leaves >60% of the live island open.
    commands
        .spawn((
            MenuOverlay,
            GlobalZIndex(60),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                padding: UiRect {
                    left: px(26),
                    top: px(26),
                    bottom: px(26),
                    right: px(26),
                },
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                ..default()
            },
            // Very subtle edge vignette so the live island breathes right beside the glass
            BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
                ColorStop::new(Color::srgba(0.0, 0.0, 0.0, 0.34), percent(0.)),
                ColorStop::new(Color::srgba(0.0, 0.0, 0.0, 0.14), percent(44.)),
                ColorStop::new(Color::NONE, percent(75.)),
            ]))]),
        ))
        .with_children(|root| {
            // 9-sliced liquid glass panel (18px shadow pad baked into texture, 22px content padding inside)
            root.spawn((
                ImageNode::new(art.glass_sheet.clone()).with_mode(NodeImageMode::Sliced(
                    TextureSlicer {
                        border: BorderRect::all(44.0),
                        center_scale_mode: SliceScaleMode::Stretch,
                        sides_scale_mode: SliceScaleMode::Stretch,
                        ..default()
                    },
                )),
                Node {
                    width: px(468),
                    padding: UiRect {
                        left: px(36),
                        right: px(36),
                        top: px(34),
                        bottom: px(34),
                    },
                    flex_direction: FlexDirection::Column,
                    row_gap: px(12),
                    ..default()
                },
            ))
            .with_children(|sheet| {
                // Header row: plain title + concentric segmented tab rail
                sheet
                    .spawn(Node {
                        width: percent(100),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        margin: UiRect::bottom(px(2)),
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn((
                            Text::new("Nēsos"),
                            TextFont {
                                font: art.font_semibold.clone(),
                                font_size: 18.,
                                ..default()
                            },
                            TextColor(TEXT_PRIMARY),
                        ));

                        // Concentric tab rail (outer 18px -> rail 10px -> pill 7px)
                        hdr.spawn((
                            Node {
                                padding: px(3).all(),
                                align_items: AlignItems::Center,
                                column_gap: px(2),
                                border: UiRect::all(px(1)),
                                ..default()
                            },
                            BackgroundColor(FILL_RAIL),
                            BorderColor::all(STROKE_SUBTLE),
                            BorderRadius::all(px(10)),
                        ))
                        .with_children(|rail| {
                            for tab in MenuTab::ALL {
                                rail.spawn((
                                    Button,
                                    Action::Tab(tab),
                                    TabPill(tab),
                                    Node {
                                        height: px(26),
                                        padding: UiRect::horizontal(px(12)),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::NONE),
                                    BorderRadius::all(px(7)),
                                ))
                                .with_children(|p| {
                                    p.spawn((
                                        TabPillText(tab),
                                        Text::new(tab.label()),
                                        TextFont {
                                            font: art.font_medium.clone(),
                                            font_size: 12.5,
                                            ..default()
                                        },
                                        TextColor(TEXT_SECONDARY),
                                    ));
                                });
                            }
                        });
                    });

                // Subtle 1px hairline divider
                sheet.spawn((
                    Node {
                        width: percent(100),
                        height: px(1),
                        ..default()
                    },
                    BackgroundColor(STROKE_SUBTLE),
                ));

                // VIDEO TAB
                sheet
                    .spawn((
                        TabPane(MenuTab::Video),
                        Node {
                            width: percent(100),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(2),
                            ..default()
                        },
                    ))
                    .with_children(|v| {
                        #[cfg(not(target_arch = "wasm32"))]
                        spawn_toggle_row(
                            v,
                            &art,
                            MenuTab::Video,
                            0,
                            RowId::Fullscreen,
                            "Fullscreen",
                        );
                        #[cfg(not(target_arch = "wasm32"))]
                        spawn_stepper_row(
                            v,
                            &art,
                            MenuTab::Video,
                            1,
                            RowId::Resolution,
                            "Resolution",
                        );
                        spawn_segmented_row(
                            v,
                            &art,
                            MenuTab::Video,
                            video_index(2),
                            RowId::Quality,
                            "Quality",
                            &["High", "Balanced", "Low"],
                        );
                        spawn_segmented_row(
                            v,
                            &art,
                            MenuTab::Video,
                            video_index(3),
                            RowId::AntiAliasing,
                            "Anti-aliasing",
                            &["FXAA", "4× MSAA", "TAA", "Off"],
                        );
                        spawn_slider_row(
                            v,
                            &art,
                            MenuTab::Video,
                            video_index(4),
                            RowId::FieldOfView,
                            "Field of view",
                        );
                        #[cfg(not(target_arch = "wasm32"))]
                        spawn_toggle_row(v, &art, MenuTab::Video, 5, RowId::VSync, "VSync");
                        spawn_slider_row(
                            v,
                            &art,
                            MenuTab::Video,
                            video_index(6),
                            RowId::Sound,
                            "Sound",
                        );
                        spawn_segmented_row(
                            v,
                            &art,
                            MenuTab::Video,
                            video_index(7),
                            RowId::MouseSpeed,
                            "Mouse speed",
                            &["Slow", "Normal", "Fast"],
                        );
                        spawn_segmented_row(
                            v,
                            &art,
                            MenuTab::Video,
                            video_index(8),
                            RowId::Hud,
                            "HUD",
                            &["Minimal", "Detailed", "Off"],
                        );
                    });

                // WORLD TAB
                sheet
                    .spawn((
                        TabPane(MenuTab::World),
                        Node {
                            display: Display::None,
                            width: percent(100),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(2),
                            ..default()
                        },
                    ))
                    .with_children(|w| {
                        spawn_segmented_row(
                            w,
                            &art,
                            MenuTab::World,
                            0,
                            RowId::Location,
                            "Location",
                            &["Meadow", "River", "Coast"],
                        );
                        spawn_segmented_row(
                            w,
                            &art,
                            MenuTab::World,
                            1,
                            RowId::Camera,
                            "Camera",
                            &["1st person", "3rd person"],
                        );
                        spawn_toggle_row(w, &art, MenuTab::World, 2, RowId::FreeFly, "Free-fly");
                        spawn_toggle_row(
                            w,
                            &art,
                            MenuTab::World,
                            3,
                            RowId::ScenicWalk,
                            "Scenic walk",
                        );
                        spawn_segmented_row(
                            w,
                            &art,
                            MenuTab::World,
                            4,
                            RowId::Torch,
                            "Torch",
                            &["Auto", "On", "Off"],
                        );
                        spawn_stepper_row(
                            w,
                            &art,
                            MenuTab::World,
                            5,
                            RowId::TimeOfDay,
                            "Time of day",
                        );
                        spawn_stepper_row(w, &art, MenuTab::World, 6, RowId::Weather, "Weather");
                        spawn_stepper_row(w, &art, MenuTab::World, 7, RowId::Wind, "Wind");
                        spawn_stepper_row(w, &art, MenuTab::World, 8, RowId::JumpTo, "Jump to");
                    });

                // CONTROLS TAB
                sheet
                    .spawn((
                        TabPane(MenuTab::Controls),
                        Node {
                            display: Display::None,
                            width: percent(100),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(1),
                            ..default()
                        },
                    ))
                    .with_children(|c| {
                        control_row(c, &art, "Move", "W A S D");
                        control_row(c, &art, "Sprint / Walk", "Shift / Alt");
                        control_row(c, &art, "Jump / Crouch", "Space / C");
                        control_row(c, &art, "Free-fly (up / down)", "F3  (Space / Ctrl)");
                        control_row(c, &art, "Toggle camera view", "V");
                        control_row(c, &art, "Toggle torch", "F");
                        control_row(c, &art, "Scenic walk", "P");
                        #[cfg(not(target_arch = "wasm32"))]
                        control_row(c, &art, "Fullscreen", "F11");
                        control_row(c, &art, "Settings", "Esc");
                    });

                // Quiet 1-line contextual note (never wraps into a wall of text)
                sheet.spawn((
                    FooterNote,
                    Text::new(""),
                    TextFont {
                        font: art.font_regular.clone(),
                        font_size: 11.5,
                        line_height: bevy::text::LineHeight::RelativeToFont(1.38),
                        ..default()
                    },
                    TextColor(TEXT_SECONDARY),
                    Node {
                        min_height: px(28),
                        padding: UiRect::horizontal(px(10)),
                        margin: UiRect::top(px(2)),
                        ..default()
                    },
                ));

                // Clean action row inside the same sheet (Resume primary solid fill, Reset & Quit ghost)
                sheet
                    .spawn(Node {
                        width: percent(100),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        margin: UiRect::top(px(4)),
                        ..default()
                    })
                    .with_children(|actions| {
                        actions
                            .spawn((
                                Button,
                                Action::Resume,
                                Node {
                                    height: px(34),
                                    padding: UiRect::horizontal(px(20)),
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                },
                                BackgroundColor(FILL_ACTIVE),
                                BorderRadius::all(px(9)),
                            ))
                            .with_children(|b| {
                                b.spawn((
                                    Text::new("Resume"),
                                    TextFont {
                                        font: art.font_semibold.clone(),
                                        font_size: 13.,
                                        ..default()
                                    },
                                    TextColor(TEXT_ON_FILL),
                                ));
                            });

                        actions
                            .spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: px(8),
                                ..default()
                            })
                            .with_children(|right| {
                                for (act, label) in [
                                    (Action::Reset, "Reset"),
                                    #[cfg(not(target_arch = "wasm32"))]
                                    (Action::Quit, "Quit game"),
                                ] {
                                    right
                                        .spawn((
                                            Button,
                                            act,
                                            Node {
                                                height: px(34),
                                                padding: UiRect::horizontal(px(14)),
                                                align_items: AlignItems::Center,
                                                justify_content: JustifyContent::Center,
                                                border: UiRect::all(px(1)),
                                                ..default()
                                            },
                                            BackgroundColor(FILL_RAIL),
                                            BorderColor::all(STROKE_SUBTLE),
                                            BorderRadius::all(px(9)),
                                        ))
                                        .with_children(|b| {
                                            b.spawn((
                                                Text::new(label),
                                                TextFont {
                                                    font: art.font_medium.clone(),
                                                    font_size: 12.5,
                                                    ..default()
                                                },
                                                TextColor(TEXT_PRIMARY),
                                            ));
                                        });
                                }
                            });
                    });
            });
        });

    commands.insert_resource(art);
    commands.insert_resource(menu);
}

#[allow(clippy::too_many_arguments)]
fn menu_input(
    mut menu: ResMut<MenuState>,
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<SceneState>,
    mut hits: Query<(&Interaction, &Action, Option<&RowFocus>), Changed<Interaction>>,
    mut exit: MessageWriter<AppExit>,
    mut smoke_opened: Local<bool>,
) {
    if state.smoke && !*smoke_opened && state.samples >= 3 {
        let args: Vec<String> = std::env::args().collect();
        if args.iter().any(|a| a == "--settings" || a == "--menu") {
            menu.open = true;
            menu.tab = MenuTab::Video;
            menu.focus_idx = video_index(3); // Anti-aliasing
            *smoke_opened = true;
        } else if args.iter().any(|a| a == "--world") {
            menu.open = true;
            menu.tab = MenuTab::World;
            menu.focus_idx = 3; // Time of day
            *smoke_opened = true;
        } else if args.iter().any(|a| a == "--controls") {
            menu.open = true;
            menu.tab = MenuTab::Controls;
            menu.focus_idx = 0;
            *smoke_opened = true;
        }
    }

    if !cfg!(target_arch = "wasm32") && !state.smoke && keys.just_pressed(KeyCode::F11) {
        menu.settings.fullscreen = !menu.settings.fullscreen;
        menu.dirty_save = true;
    }

    if !state.smoke && keys.just_pressed(KeyCode::Escape) {
        menu.open = !menu.open;
        return;
    }

    if !menu.open {
        return;
    }

    if !state.smoke && keys.just_pressed(KeyCode::Tab) {
        let back = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        menu.tab = menu.tab.step(if back { -1 } else { 1 });
        menu.focus_idx = 0;
    }

    let mut action = None;
    for (interaction, act, row_focus) in &mut hits {
        if let Some(rf) = row_focus
            && *interaction != Interaction::None
            && rf.tab == menu.tab
        {
            menu.focus_idx = rf.index;
        }
        if *interaction == Interaction::Pressed {
            action = Some(*act);
        }
    }

    let rows = RowId::rows_for(menu.tab);
    if !rows.is_empty() {
        if menu.focus_idx >= rows.len() {
            menu.focus_idx = rows.len() - 1;
        }
        if keys.just_pressed(KeyCode::ArrowDown) {
            menu.focus_idx = (menu.focus_idx + 1) % rows.len();
        }
        if keys.just_pressed(KeyCode::ArrowUp) {
            menu.focus_idx = (menu.focus_idx + rows.len() - 1) % rows.len();
        }
    }

    if action.is_none()
        && let Some(row) = menu.focused_row()
    {
        if keys.just_pressed(KeyCode::ArrowLeft) {
            action = Some(Action::RowStep(row, -1));
        } else if keys.just_pressed(KeyCode::ArrowRight)
            || keys.just_pressed(KeyCode::Enter)
            || keys.just_pressed(KeyCode::Space)
        {
            action = Some(Action::RowStep(row, 1));
        }
    }

    if let Some(act) = action {
        match act {
            Action::Tab(t) => {
                menu.tab = t;
                menu.focus_idx = 0;
            }
            Action::Resume => menu.open = false,
            Action::Quit => {
                exit.write(AppExit::Success);
            }
            Action::Reset => {
                menu.settings = SavedSettings::default();
                menu.time_idx = 0;
                menu.weather_idx = 0;
                menu.wind_idx = 0;
                menu.torch_idx = 0;
                menu.tour_on = false;
                menu.pending_time_apply = true;
                menu.pending_weather_apply = true;
                menu.pending_wind_apply = true;
                menu.pending_view_toggle = Some(false);
                menu.pending_tour_toggle = Some(false);
                menu.pending_torch_mode = Some(TorchMode::Auto);
                menu.dirty_save = true;
            }
            Action::RowStep(row, dir) => menu.step_row(row, dir),
            Action::RowSet(row, val) => menu.set_row_value(row, val),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_menu_changes(
    mut commands: Commands,
    mut menu: ResMut<MenuState>,
    mut overlay: Single<&mut Node, With<MenuOverlay>>,
    mut tab_panes: Query<(&TabPane, &mut Node), Without<MenuOverlay>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut win: Single<(&mut Window, &mut CursorOptions)>,
    (mut quality, mut tour, mut hint): (
        ResMut<QualityState>,
        ResMut<ScenicTour>,
        ResMut<HudHintState>,
    ),
    (mut state, mut weather, mut wind, mut audio, mut player_view): (
        ResMut<SceneState>,
        ResMut<WeatherState>,
        ResMut<WindField>,
        ResMut<SoundscapeState>,
        ResMut<PlayerView>,
    ),
    mut cam: Single<(Entity, &mut Transform, &mut Projection), With<DownsCamera>>,
    mut status_pill: Query<&mut Visibility, With<HudStatusPill>>,
) {
    overlay.display = if menu.open {
        Display::Flex
    } else {
        Display::None
    };

    for (pane, mut node) in &mut tab_panes {
        node.display = if pane.0 == menu.tab {
            Display::Flex
        } else {
            Display::None
        };
    }

    if !menu.smoke && !cfg!(target_arch = "wasm32") {
        if menu.open {
            if !win.1.visible || win.1.grab_mode != CursorGrabMode::None {
                win.1.visible = true;
                win.1.grab_mode = CursorGrabMode::None;
            }
        } else if mouse_buttons.just_pressed(MouseButton::Left)
            && win.0.focused
            && win.1.grab_mode != CursorGrabMode::Locked
        {
            win.1.visible = false;
            win.1.grab_mode = CursorGrabMode::Locked;
        }
    }

    if !menu.open {
        if menu.settings.quality != quality.preset {
            menu.settings.quality = quality.preset;
            menu.dirty_save = true;
        }
        menu.tour_on = tour.active;
        menu.fly_on = player_view.is_flying();
        if menu.settings.third_person != player_view.third {
            menu.settings.third_person = player_view.third;
            menu.dirty_save = true;
        }
        let cur_vsync = win.0.present_mode != PresentMode::AutoNoVsync;
        if menu.settings.vsync != cur_vsync {
            menu.settings.vsync = cur_vsync;
            menu.dirty_save = true;
        }
        if audio.muted && menu.settings.volume_idx != 0 {
            menu.settings.volume_idx = 0;
            menu.dirty_save = true;
        } else if !audio.muted && menu.settings.volume_idx == 0 {
            menu.settings.volume_idx = 4;
            menu.dirty_save = true;
        }
    }

    if !menu.smoke {
        let want_mode = if menu.settings.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        };
        if win.0.mode != want_mode {
            win.0.mode = want_mode;
        }
        if !menu.settings.fullscreen {
            let (w, h) = menu.settings.resolution();
            if win.0.resolution.physical_size() != UVec2::new(w, h) {
                win.0.set_maximized(false);
                win.0.resolution.set_physical_resolution(w, h);
            }
        }
        let want_present = if menu.settings.vsync {
            PresentMode::AutoVsync
        } else {
            PresentMode::AutoNoVsync
        };
        if win.0.present_mode != want_present {
            win.0.present_mode = want_present;
        }
    }

    if let Projection::Perspective(ref mut p) = *cam.2 {
        let target_fov = menu.settings.fov_degrees().to_radians();
        if (p.fov - target_fov).abs() > 1e-4 {
            p.fov = target_fov;
        }
    }

    if quality.preset != menu.settings.quality {
        quality.preset = menu.settings.quality;
        quality.dirty = true;
        hint.hud_dirty = true;
    }

    if menu.applied_aa != menu.settings.aa {
        menu.applied_aa = menu.settings.aa;
        let mut cam_cmd = commands.entity(cam.0);
        menu.applied_aa.apply_live(&mut cam_cmd);
    }

    if !audio.smoke_muted {
        audio.muted = menu.settings.volume_idx == 0;
        audio.master_gain = menu.audio_gain();
    }

    let hud_mode = menu.hud_mode();
    let want_expanded = hud_mode == HudMode::Detailed;
    if state.hud_expanded != want_expanded {
        state.hud_expanded = want_expanded;
        hint.hud_dirty = true;
    }
    let show_hud = hud_mode != HudMode::Off && !menu.open && !hint.clean;
    let target_vis = if show_hud {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut status_pill {
        if *vis != target_vis {
            *vis = target_vis;
        }
    }

    if let Some(third) = menu.pending_view_toggle.take() {
        player_view.set_third_person(third, &cam.1);
        if third && tour.active {
            tour.active = false;
            menu.tour_on = false;
        }
    }
    if let Some(fly) = menu.pending_fly_toggle.take() {
        player_view.set_flying(fly, &mut cam.1);
        if fly && tour.active {
            tour.active = false;
            menu.tour_on = false;
        }
        hint.hud_dirty = true;
    }
    if let Some(active) = menu.pending_tour_toggle.take() {
        tour.active = active;
        if active {
            tour.progress = tour.nearest_progress(cam.1.translation.xz());
        }
        hint.hud_dirty = true;
    }
    if let Some(mode) = menu.pending_torch_mode.take() {
        player_view.set_torch_mode(mode);
    }
    if menu.pending_time_apply {
        menu.pending_time_apply = false;
        match menu.time_idx {
            0 => state.time_locked = false,
            1 => {
                state.day_phase = PHASE_MORNING;
                state.time_locked = true;
            }
            2 => {
                state.day_phase = PHASE_SUNSET;
                state.time_locked = true;
            }
            3 => {
                state.day_phase = PHASE_DUSK;
                state.time_locked = true;
            }
            _ => {
                state.day_phase = PHASE_NIGHT;
                state.time_locked = true;
            }
        }
        state.golden_hour = state.time_of_day().golden_hour;
    }
    if menu.pending_weather_apply {
        menu.pending_weather_apply = false;
        match menu.weather_idx {
            0 => weather.set_auto_cycle(),
            1 => weather.set_fixed_preset(WeatherPreset::Clear),
            2 => weather.set_fixed_preset(WeatherPreset::Overcast),
            _ => weather.set_fixed_preset(WeatherPreset::Rain),
        }
        hint.hud_dirty = true;
    }
    if menu.pending_wind_apply {
        menu.pending_wind_apply = false;
        match menu.wind_idx {
            0 => wind.set_auto(),
            1 => wind.set_fixed_preset(2),
            2 => wind.set_fixed_preset(0),
            _ => wind.set_fixed_preset(1),
        }
        hint.hud_dirty = true;
    }
    if let Some(vp) = menu.pending_teleport.take() {
        *cam.1 = match vp {
            1 => river_bank_view(),
            2 => wide_ridge_view(),
            3 => grove_view(),
            4 => woodland_floor(),
            5 => fauna::view(),
            6 => coast::coast_view(),
            7 => coast::coast_aerial_view(),
            _ => overlook_view(),
        };
        if vp == 7 {
            player_view.set_flying(true, &mut cam.1);
        }
        player_view.reset_after_teleport(&cam.1);
        tour.active = false;
        menu.tour_on = false;
        hint.hud_dirty = true;
    }

    if menu.dirty_save {
        menu.dirty_save = false;
        if !menu.smoke {
            menu.settings.save_to_disk();
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_menu_visuals(
    menu: Res<MenuState>,
    mut tab_pills: Query<
        (&TabPill, &mut BackgroundColor),
        (Without<RowBg>, Without<SegBtn>, Without<ToggleTrack>, Without<ToggleKnob>),
    >,
    mut tab_texts: Query<
        (&TabPillText, &mut TextColor),
        (Without<RowLabel>, Without<SegBtnText>, Without<ValueLabel>),
    >,
    mut row_bgs: Query<
        (&RowBg, &mut BackgroundColor),
        (Without<TabPill>, Without<SegBtn>, Without<ToggleTrack>, Without<ToggleKnob>),
    >,
    mut row_labels: Query<
        (&RowLabel, &mut TextColor),
        (Without<TabPillText>, Without<SegBtnText>, Without<ValueLabel>),
    >,
    mut seg_btns: Query<
        (&SegBtn, &mut BackgroundColor),
        (Without<TabPill>, Without<RowBg>, Without<ToggleTrack>, Without<ToggleKnob>),
    >,
    mut seg_texts: Query<
        (&SegBtnText, &mut TextColor),
        (Without<TabPillText>, Without<RowLabel>, Without<ValueLabel>),
    >,
    mut tracks: Query<
        (&ToggleTrack, &mut Node, &mut BackgroundColor),
        (
            Without<TabPill>,
            Without<RowBg>,
            Without<SegBtn>,
            Without<ToggleKnob>,
            Without<SliderFill>,
        ),
    >,
    mut knobs: Query<
        (&ToggleKnob, &mut BackgroundColor),
        (Without<TabPill>, Without<RowBg>, Without<SegBtn>, Without<ToggleTrack>),
    >,
    mut sliders: Query<(&SliderFill, &mut Node), Without<ToggleTrack>>,
    mut val_labels: Query<
        (&ValueLabel, &mut Text, &mut TextColor),
        (Without<FooterNote>, Without<TabPillText>, Without<RowLabel>, Without<SegBtnText>),
    >,
    mut footer: Query<&mut Text, (With<FooterNote>, Without<ValueLabel>)>,
) {
    if !menu.open {
        return;
    }

    // Active tab uses clean solid luminous fill (never glass on glass)
    for (tp, mut bg) in &mut tab_pills {
        bg.0 = if tp.0 == menu.tab {
            FILL_ACTIVE
        } else {
            Color::NONE
        };
    }
    for (tt, mut color) in &mut tab_texts {
        color.0 = if tt.0 == menu.tab {
            TEXT_ON_FILL
        } else {
            TEXT_SECONDARY
        };
    }

    // Focused row quiet luminous wash
    for (rb, mut bg) in &mut row_bgs {
        bg.0 = if rb.tab == menu.tab && rb.index == menu.focus_idx {
            FILL_HOVER
        } else {
            Color::NONE
        };
    }
    for (rl, mut color) in &mut row_labels {
        let disabled = rl.row == RowId::Resolution && menu.settings.fullscreen;
        color.0 = if disabled {
            TEXT_DISABLED
        } else if rl.tab == menu.tab && rl.index == menu.focus_idx {
            Color::WHITE
        } else {
            TEXT_PRIMARY
        };
    }

    // Segmented controls: solid white fill on active choice
    for (sb, mut bg) in &mut seg_btns {
        bg.0 = if menu.row_value_idx(sb.row) == sb.choice {
            FILL_ACTIVE
        } else {
            Color::NONE
        };
    }
    for (st, mut color) in &mut seg_texts {
        color.0 = if menu.row_value_idx(st.row) == st.choice {
            TEXT_ON_FILL
        } else {
            TEXT_SECONDARY
        };
    }

    // Toggle switches
    for (tr, mut node, mut bg) in &mut tracks {
        let on = menu.row_value_idx(tr.0) == 1;
        node.justify_content = if on {
            JustifyContent::FlexEnd
        } else {
            JustifyContent::FlexStart
        };
        bg.0 = if on { FILL_ACTIVE } else { FILL_RAIL };
    }
    for (kn, mut bg) in &mut knobs {
        let on = menu.row_value_idx(kn.0) == 1;
        bg.0 = if on { TEXT_ON_FILL } else { TEXT_PRIMARY };
    }

    // Continuous slider fills
    for (sf, mut node) in &mut sliders {
        let max_step = (MenuState::row_choice_count(sf.0).saturating_sub(1)).max(1) as f32;
        let frac = (menu.row_value_idx(sf.0) as f32 / max_step).clamp(0.0, 1.0);
        node.width = percent(frac * 100.0);
    }

    // Value labels (with disabled-with-reason styling on Resolution when fullscreen)
    for (vl, mut txt, mut color) in &mut val_labels {
        let label = menu.row_value_label(vl.0);
        if txt.0 != label {
            txt.0 = label;
        }
        let disabled = vl.0 == RowId::Resolution && menu.settings.fullscreen;
        color.0 = if disabled {
            TEXT_DISABLED
        } else {
            TEXT_PRIMARY
        };
    }

    // Quiet 1-line footnote
    let note = if let Some(row) = menu.focused_row() {
        row.note(menu.settings.fullscreen)
    } else {
        "Click anywhere to lock mouse look, or press Esc anytime for settings."
    };
    for mut t in &mut footer {
        if t.0 != note {
            t.0 = note.to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_settings_roundtrip_and_clamps_invalid_values() {
        let orig = SavedSettings {
            fullscreen: true,
            res_idx: 2,
            quality: QualityPreset::Balanced,
            aa: AntiAliasing::Msaa4,
            fov_idx: 4,
            vsync: true,
            volume_idx: 3,
            hud_idx: 1,
            sens_idx: 2,
            third_person: true,
        };
        let encoded = orig.serialize();
        let decoded = SavedSettings::parse(&encoded);
        assert_eq!(decoded, orig);

        let noisy =
            "fullscreen=1\nres=999\nquality=bogus\naa=off\nfov=99\nvolume=99\nhud=99\nsens=99\nthird=1\n";
        let clamped = SavedSettings::parse(noisy);
        assert!(clamped.fullscreen);
        assert_eq!(clamped.res_idx, RESOLUTIONS.len() - 1);
        assert_eq!(clamped.quality, QualityPreset::High);
        assert_eq!(clamped.aa, AntiAliasing::Off);
        assert_eq!(clamped.fov_idx, FOV_STEPS.len() - 1);
        assert_eq!(clamped.volume_idx, 4);
        assert_eq!(clamped.hud_idx, 2);
        assert_eq!(clamped.sens_idx, SENS_STEPS.len() - 1);
        assert!(clamped.third_person);
    }

    #[test]
    fn menu_state_audio_ducks_when_paused_and_disabled_res_explains_why() {
        let launch = LaunchConfig::from_args::<[&str; 0], _>([]);
        let mut menu = MenuState::from_launch(&launch, true);
        assert!(!menu.is_open());
        assert!((menu.audio_gain() - 1.0).abs() < 1e-4);
        menu.open = true;
        assert!(menu.is_open());
        assert!(menu.audio_gain() < 0.25 && menu.audio_gain() > 0.05);
        menu.settings.volume_idx = 0;
        assert_eq!(menu.audio_gain(), 0.0);

        menu.settings.fullscreen = true;
        assert_eq!(menu.row_value_label(RowId::Resolution), "Windowed only");
        assert!(RowId::Resolution.note(true).contains("fullscreen"));
    }
}

// Browser display mode, resolution and presentation are fixed by the page.
fn video_index(index: usize) -> usize {
    if cfg!(target_arch = "wasm32") {
        index - if index > 5 { 3 } else { 2 }
    } else {
        index
    }
}
