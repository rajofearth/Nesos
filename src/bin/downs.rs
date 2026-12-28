//! Nēsos — Mega-Scale Rolling Downs, Highland Mountains & Multi-Species GPU-Instanced Flora.
//! Run with: cargo run --release --target aarch64-pc-windows-msvc --bin downs
//! Flags: [--third] --smoke [--river | --wide | --grove | --lookdown | --fauna] [--res WxH] [--quality high|balanced|perf] [--aa fxaa|msaa4|taa] [--tour] [--open] [--sunset | --night | --dawn] [--rain | --overcast] [--out <path.png>]

#[path = "../downs/mod.rs"]
mod downs;

use bevy::prelude::*;

#[cfg(target_arch = "wasm32")]
fn resolve_asset_path() -> String {
    "assets".into()
}

#[cfg(not(target_arch = "wasm32"))]
fn resolve_asset_path() -> String {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
        && dir.join("assets").is_dir()
    {
        return "assets".into();
    }
    if let Ok(cwd) = std::env::current_dir()
        && cwd.join("assets").is_dir()
    {
        return cwd.join("assets").to_string_lossy().into_owned();
    }
    "assets".into()
}

fn main() {
    let launch = downs::quality::LaunchConfig::from_env();
    let mut app = App::new();
    #[cfg(target_arch = "wasm32")]
    app.add_systems(PreUpdate, drag_look.after(bevy::input::InputSystems))
        .add_systems(Last, report_ready);
    app.insert_resource(launch)
        .insert_resource(ClearColor(Color::srgb(0.52, 0.68, 0.85)))
        .add_plugins((
            DefaultPlugins
                .set(AssetPlugin {
                    #[cfg(target_arch = "wasm32")]
                    meta_check: bevy::asset::AssetMetaCheck::Never,
                    file_path: resolve_asset_path(),
                    ..default()
                })
                .set(bevy::render::RenderPlugin {
                    render_creation: bevy::render::settings::WgpuSettings {
                        #[cfg(target_arch = "wasm32")]
                        backends: Some(bevy::render::settings::Backends::BROWSER_WEBGPU),
                        #[cfg(not(target_arch = "wasm32"))]
                        backends: Some(bevy::render::settings::Backends::from_env().unwrap_or(
                            bevy::render::settings::Backends::VULKAN
                                | bevy::render::settings::Backends::DX12,
                        )),
                        ..default()
                    }
                    .into(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        #[cfg(target_arch = "wasm32")]
                        canvas: Some("#game".into()),
                        title: "Nēsos  /  Rolling Downs".into(),
                        mode: if launch.fullscreen {
                            bevy::window::WindowMode::BorderlessFullscreen(
                                bevy::window::MonitorSelection::Current,
                            )
                        } else {
                            bevy::window::WindowMode::Windowed
                        },
                        present_mode: if launch.vsync {
                            bevy::window::PresentMode::AutoVsync
                        } else {
                            bevy::window::PresentMode::AutoNoVsync
                        },
                        resolution: bevy::window::WindowResolution::new(
                            launch.width,
                            launch.height,
                        )
                        .with_scale_factor_override(1.0),
                        ..default()
                    }),
                    ..default()
                }),
            MaterialPlugin::<downs::DownsTerrainMat> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            },
            MaterialPlugin::<downs::DownsMountainsMat> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            },
            MaterialPlugin::<downs::DownsWaterMat> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            },
            MaterialPlugin::<downs::DownsSkyMat> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            },
            MaterialPlugin::<downs::woods::Canopy> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            },
        ))
        .add_plugins((
            downs::grass::DownsGrassPlugin,
            downs::understory::UnderstoryPlugin,
            downs::river_life::RiverLifePlugin,
            downs::coast::CoastPlugin,
            downs::weather::WeatherPlugin,
            downs::wildlife::WildlifePlugin,
            downs::fauna::FaunaPlugin,
            downs::audio::AudioPlugin,
            downs::fireflies::FirefliesPlugin,
            downs::lens_flare::LensFlarePlugin,
            downs::quality::QualityHudPlugin,
            downs::menu::MenuPlugin,
            downs::player::PlayerPlugin,
        ))
        .add_systems(
            Startup,
            (
                downs::wind::init,
                downs::field::init,
                downs::setup,
                downs::woods::init,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                downs::wind::simulate,
                downs::field::update,
                downs::control,
                downs::sync_materials,
                downs::woods::update,
            )
                .chain(),
        )
        .run();
}

// Leave Escape and the cursor to the browser. Trackpads can drag in short strokes.
#[cfg(target_arch = "wasm32")]
fn drag_look(
    buttons: Res<ButtonInput<MouseButton>>,
    mut motion: ResMut<bevy::input::mouse::AccumulatedMouseMotion>,
) {
    if !buttons.pressed(MouseButton::Left) {
        motion.delta = Vec2::ZERO;
    }
}

#[cfg(target_arch = "wasm32")]
fn report_ready(mut frames: Local<u8>) {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = nesosReady)]
        fn ready();
    }
    if *frames == 5 {
        ready();
    }
    *frames = frames.saturating_add(1);
}
