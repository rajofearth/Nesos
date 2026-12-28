//! North-up survey generated from the collision heightfield. J cycles scales.
use super::{DownsCamera, SceneState, menu::MenuState, player::View, quality::ScenicTour};
use bevy::prelude::*;

struct Sheet {
    name: &'static str,
    file: &'static str,
    center: Vec2,
    size: Vec2,
}
impl Sheet {
    fn uv(&self, p: Vec2) -> Vec2 {
        (p - self.center) / self.size + 0.5
    }
}
const SHEETS: [Sheet; 2] = [
    Sheet {
        name: "SOUTH COVE   /   800 m",
        file: "survey_cove.png",
        center: Vec2::new(0., 145.),
        size: Vec2::new(800., 600.),
    },
    Sheet {
        name: "ISLAND   /   13 km",
        file: "survey_island.png",
        center: Vec2::new(0., -2450.),
        size: Vec2::new(13000., 8000.),
    },
];
#[derive(Component)]
struct SheetPanel(usize);
#[derive(Component)]
struct Pin {
    sheet: usize,
    player: bool,
}
pub struct SurveyPlugin;
impl Plugin for SurveyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, setup)
            .add_systems(Update, update.after(super::control));
    }
}
fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    for (i, s) in SHEETS.iter().enumerate() {
        let h = 64. * s.size.y / s.size.x;
        commands
            .spawn((
                SheetPanel(i),
                ImageNode::new(assets.load(s.file)),
                Node {
                    display: Display::None,
                    position_type: PositionType::Absolute,
                    left: percent(50),
                    margin: UiRect::left(Val::VMin(-42.)),
                    top: percent(19),
                    width: Val::VMin(84.),
                    height: Val::VMin(h * 84. / 64.),
                    ..default()
                },
                GlobalZIndex(30),
            ))
            .with_children(|parent| {
                for player in [false, true] {
                    let size = if player { 10. } else { 18. };
                    let color = if player {
                        Color::WHITE
                    } else {
                        Color::srgb(1., 0.65, 0.12)
                    };
                    parent.spawn((
                        Pin { sheet: i, player },
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(size),
                            height: px(size),
                            margin: UiRect::all(px(-size / 2.)),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BorderRadius::MAX,
                        BorderColor::all(Color::BLACK),
                        BackgroundColor(color),
                    ));
                }
                parent.spawn((
                    Text::new(format!(
                        "  {}      N ↑     |     White  You      Gold  Objective      [J] {}  ",
                        s.name,
                        if i == 0 { "Island" } else { "Close" }
                    )),
                    TextFont {
                        font_size: 15.,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.02, 0.05, 0.06, 0.96)),
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: percent(100),
                        width: percent(100),
                        padding: UiRect::vertical(px(9)),
                        ..default()
                    },
                ));
            });
    }
}
#[allow(clippy::too_many_arguments)]
fn update(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<SceneState>,
    menu: Res<MenuState>,
    tour: Res<ScenicTour>,
    view: Res<View>,
    signal: Res<super::rescue::Signal>,
    cam: Single<&Transform, With<DownsCamera>>,
    mut panels: Query<(&SheetPanel, &mut Node), Without<Pin>>,
    mut pins: Query<(&Pin, &mut Node)>,
    mut mode: Local<Option<usize>>,
) {
    let current = mode.get_or_insert_with(|| {
        if state.smoke && std::env::args().any(|a| a == "--island-map") {
            2
        } else if state.smoke && std::env::args().any(|a| a == "--cove-map") {
            1
        } else {
            0
        }
    });
    if !menu.is_open() && !state.smoke && keys.just_pressed(KeyCode::KeyJ) {
        *current = (*current + 1) % 3;
    }
    for (panel, mut node) in &mut panels {
        let show = !menu.is_open() && !tour.active && *current == panel.0 + 1;

        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    if *current == 0 {
        return;
    }
    for (pin, mut node) in &mut pins {
        if pin.sheet + 1 != *current {
            continue;
        }
        let pos = if pin.player {
            Some(view.contact(cam.translation.xz()).xy())
        } else {
            signal.target()
        };
        let uv = pos
            .map(|p| SHEETS[pin.sheet].uv(p))
            .unwrap_or(Vec2::NEG_ONE);
        node.display = if uv.min_element() >= 0. && uv.max_element() <= 1. {
            Display::Flex
        } else {
            Display::None
        };
        node.left = percent(100. * uv.x);
        node.top = percent(100. * uv.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cove_and_highlands_are_on_chart() {
        for p in [
            Vec2::new(-58., 42.),
            Vec2::new(-68., 330.),
            Vec2::new(0., -6100.),
        ] {
            let uv = SHEETS[1].uv(p);
            assert!(uv.min_element() > 0. && uv.max_element() < 1.);
        }
    }
    #[test]
    #[ignore = "regenerate the two survey PNGs after terrain changes"]
    fn bake_survey() {
        use bevy::{
            asset::RenderAssetUsages,
            render::render_resource::{Extent3d, TextureDimension, TextureFormat},
        };
        for s in SHEETS {
            let width = 1300u32;
            let height = (width as f32 * s.size.y / s.size.x).round() as u32;
            let step = s.size.x / width as f32;
            let mut pixels = Vec::new();
            let mut land = 0;
            for y in 0..height {
                for x in 0..width {
                    let p =
                        s.center + Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * step - s.size * 0.5;
                    let h = super::super::terrain_height(p);
                    let rgb = if h <= 0. {
                        Vec3::new(63., 141., 146.)
                            .lerp(Vec3::new(19., 53., 68.), (-h / 10.).sqrt().min(1.))
                    } else {
                        land += 1;
                        let gradient =
                            (h - super::super::terrain_height(p - Vec2::splat(step))) / step;
                        let shade = (1. - gradient * 0.63).clamp(0.48, 1.45);
                        let base = Vec3::new(199., 187., 134.)
                            .lerp(Vec3::new(94., 132., 85.), (h / 2.).min(1.))
                            .lerp(Vec3::new(49., 83., 63.), (h / 35.).min(1.))
                            .lerp(Vec3::new(193., 184., 161.), (h / 700.).sqrt().min(1.));
                        let interval = if step < 1. { 5. } else { 100. };
                        base * shade
                            * if (h % interval) < interval * 0.04 {
                                0.83
                            } else {
                                1.
                            }
                    };
                    pixels.extend([rgb.x as u8, rgb.y as u8, rgb.z as u8, 255]);
                }
            }
            println!(
                "{} dry area {:.2} km2",
                s.file,
                land as f32 * step * step / 1e6
            );
            Image::new(
                Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                pixels,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            )
            .try_into_dynamic()
            .unwrap()
            .save(format!("assets/{}", s.file))
            .unwrap();
        }
    }
}
