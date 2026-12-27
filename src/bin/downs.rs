//! Nēsos — Mega-Scale Rolling Downs, Highland Mountains & Multi-Species GPU-Instanced Flora.
//! Run with: cargo run --release --target aarch64-pc-windows-msvc --bin downs
//! Flags: [--third] --smoke [--river | --wide | --grove | --lookdown | --fauna] [--res WxH] [--quality high|balanced|perf] [--aa fxaa|msaa4|taa] [--tour] [--open] [--sunset | --night | --dawn] [--rain | --overcast] [--out <path.png>]

#[path = "../downs/mod.rs"]
mod downs;

use bevy::prelude::*;

fn main() {
    let launch = downs::quality::LaunchConfig::from_env();
    App::new()
        .insert_resource(launch)
        .insert_resource(ClearColor(Color::srgb(0.52, 0.68, 0.85)))
        .add_plugins((
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: "assets".into(),
                    ..default()
                })
                .set(bevy::render::RenderPlugin {
                    render_creation: bevy::render::settings::WgpuSettings {
                        backends: Some(
                            bevy::render::settings::Backends::from_env()
                                .unwrap_or(bevy::render::settings::Backends::VULKAN),
                        ),
                        ..default()
                    }
                    .into(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Nēsos  /  Rolling Downs".into(),
                        present_mode: bevy::window::PresentMode::AutoNoVsync,
                        resolution: bevy::window::WindowResolution::new(launch.width, launch.height)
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
            downs::weather::WeatherPlugin,
            downs::wildlife::WildlifePlugin,
            downs::fauna::FaunaPlugin,
            downs::audio::AudioPlugin,
            downs::fireflies::FirefliesPlugin,
            downs::quality::QualityHudPlugin,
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
