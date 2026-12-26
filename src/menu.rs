use super::{Player, Session};
use bevy::{
    asset::RenderAssetUsages,
    color::Alpha,
    math::Rot2,
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        view::ColorGrading,
    },
    window::{CursorGrabMode, CursorOptions},
};

#[derive(Component)]
pub struct Hud(pub bool);
#[derive(Component, Clone, Copy, PartialEq)]
enum Page {
    Play,
    Pause,
    Settings,
    Keys,
}
#[derive(Resource)]
pub struct Menu {
    page: Page,
    values: [usize; 11],
    smoke: bool,
}
#[derive(Resource, Default)]
struct Focus(usize);
const OPTIONS: [(&str, &[&str]); 11] = [
    ("Display", &["1280 x 800", "1920 x 1200", "Fullscreen"]),
    ("Shadows", &["Off", "On"]),
    ("Anti-aliasing", &["FXAA", "4x MSAA", "Off", "TAA"]),
    ("Bloom", &["Off", "On"]),
    ("Colour", &["Natural", "Cinema"]),
    ("Mouse sensitivity", &["Slow", "Normal", "Fast"]),
    ("Volume", &["Muted", "25%", "50%", "75%", "100%"]),
    ("HUD", &["Off", "FPS", "Full"]),
    (
        "Quality preset",
        &["Balanced", "Ultra", "Performance", "Custom"],
    ),
    ("Time", &["Day", "Night"]),
    ("Render scale", &["100%", "80%", "67%"]),
];
const DEFAULT: [usize; 11] = [0, 1, 0, 1, 1, 1, 4, 1, 0, 0, 0];
const TIPS: [&str; 11] = [
    "Borderless fullscreen fills this display. Window sizes grey out while fullscreen; press F11 to return to a window.",
    "Sun shadows across the valley. Off lifts the frame rate on older cards, On grounds every trunk and ridge.",
    "Softens jagged edges on foliage and far ridges. TAA adds contact shading, motion blur and volume lighting.",
    "Soft glow around bright sky and water highlights. Costs a little frame time.",
    "Natural keeps daylight neutral. Cinema deepens contrast and warms the greens.",
    "How far the view turns per mouse count. Slow suits careful survey work.",
    "Master level for wind, water and footsteps.",
    "Off hides the readout. FPS shows only the frame counter. Full adds the expedition detail.",
    "Sets shadows, anti-aliasing, bloom and render scale together. Changing one of them by hand leaves it Custom.",
    "Holds the valley at midday or midnight. The sun does not move while paused.",
    "Draws the scene below window size, then scales up. Lower is faster and softer, higher is crisper.",
];
const EXTRA: [(&str, &str); 2] = [
    (
        "Restore defaults",
        "Puts every setting back to its original value. The window size is restored too.",
    ),
    (
        "Back",
        "Returns to the pause menu. Changes are already saved.",
    ),
];
impl Menu {
    pub fn stopped(&self) -> bool {
        self.page != Page::Play
    }
    pub fn sensitivity(&self) -> f32 {
        [0.0012, 0.002, 0.0034][self.values[5]]
    }
    pub fn volume(&self) -> f32 {
        if self.stopped() {
            0.
        } else {
            self.values[6] as f32 * 0.25
        }
    }
    fn rows(&self) -> usize {
        match self.page {
            Page::Play => 0,
            Page::Pause => 4,
            Page::Settings => OPTIONS.len() + 2,
            Page::Keys => 1,
        }
    }
}
#[derive(Component, Clone, Copy, PartialEq)]
enum Action {
    Open,
    Resume,
    Settings,
    Keys,
    Back,
    Quit,
    Option(usize),
    Set(usize, usize),
    Defaults,
}
#[derive(Component, Clone, Copy)]
struct Nav {
    page: Page,
    index: usize,
}
#[derive(Component)]
struct Brush {
    page: Page,
    index: usize,
}
#[derive(Component)]
struct InkText {
    page: Page,
    index: usize,
}
#[derive(Component)]
struct ValueText {
    option: usize,
}
#[derive(Component)]
struct Switch {
    option: usize,
}
#[derive(Component)]
struct Knob {
    option: usize,
}
#[derive(Component)]
struct Segment {
    option: usize,
    choice: usize,
}
#[derive(Component)]
struct Affordance;
#[derive(Component)]
struct TipTitle;
#[derive(Component)]
struct TipValue;
#[derive(Component)]
struct TipBody;
const ON_FOOT: [(&str, &[&str]); 6] = [
    ("Move", &["W", "A", "S", "D"]),
    ("Sprint", &["Shift"]),
    ("Look around", &["Mouse"]),
    ("Toggle camera", &["V"]),
    ("Cycle character", &["C"]),
    ("Torch", &["F"]),
];
const INTERFACE: [(&str, &[&str]); 5] = [
    ("Pause / back", &["Esc"]),
    ("Free cursor (hold)", &["Alt"]),
    ("HUD mode", &["F1"]),
    ("Display mode", &["F4"]),
    ("Fullscreen", &["F11"]),
];
const VIEWPOINTS: [(&str, &[&str]); 3] =
    [("Grove", &["F2"]), ("River", &["F3"]), ("Reach", &["F5"])];

pub fn plugin(app: &mut App) {
    app.init_resource::<Focus>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                input,
                paint,
                sync_values,
                sync_switches,
                sync_tips,
                apply,
                atmosphere,
                scale_view,
            )
                .chain()
                .before(super::walk),
        );
}
fn preset(v: &mut [usize; 11], level: usize) {
    v[8] = level;
    v[10] = if level == 2 { 1 } else { 0 };
    let display = v[0];
    v[..5].copy_from_slice(&match level {
        1 => [1, 1, 3, 1, 1],
        2 => [0, 0, 0, 0, 0],
        _ => [0, 1, 0, 1, 1],
    });
    v[0] = display;
}
fn setup(
    mut c: Commands,
    session: Res<Session>,
    mut fonts: ResMut<Assets<Font>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut values = DEFAULT;
    if !session.smoke {
        if let Ok(s) = std::fs::read_to_string("settings-v3.txt") {
            for (i, v) in s.split_whitespace().take(11).enumerate() {
                if let Ok(n) = v.parse::<usize>() {
                    if n < OPTIONS[i].1.len() {
                        values[i] = n;
                    }
                }
            }
        }
    }
    if std::env::args().any(|a| a == "--native") {
        values[0] = 1
    }
    if std::env::args().any(|a| a == "--compact") {
        values[0] = 0
    }
    if std::env::args().any(|a| a == "--ultra") {
        preset(&mut values, 1);
    }
    if std::env::args().any(|a| a == "--night") {
        values[9] = 1;
    }
    if std::env::args().any(|a| a == "--scaled") {
        values[10] = 1;
    }
    c.insert_resource(Menu {
        page: Page::Play,
        values,
        smoke: session.smoke,
    });
    let faces = load_faces(&mut fonts);
    let brush = brush_texture(&mut images);
    // On foot: a quiet pause affordance that appears while the cursor is free.
    c.spawn((
        Page::Play,
        Node {
            position_type: PositionType::Absolute,
            left: px(30),
            top: px(26),
            ..default()
        },
        GlobalZIndex(50),
    ))
    .with_children(|root| {
        root.spawn((
            Button,
            Action::Open,
            Affordance,
            Nav {
                page: Page::Play,
                index: 0,
            },
            Node {
                height: px(26),
                align_items: AlignItems::Center,
                column_gap: px(9),
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .with_children(|b| {
            keycap(b, &faces.body, "Esc");
            b.spawn((
                Text::new("Pause"),
                TextFont {
                    font: faces.body.clone(),
                    font_size: 11.5,
                    ..default()
                },
                TextColor(ivory_dim()),
            ));
        });
    });

    c.spawn((Page::Pause, sheet_root(), GlobalZIndex(50)))
        .with_children(|root| {
            scrim(root);
            column(root, 470., |col| {
                header(col, &faces, "Paused", "The valley holds its breath.");
                rule(col);
                nav_item(
                    col,
                    &faces,
                    &brush,
                    Page::Pause,
                    0,
                    Action::Resume,
                    "Resume",
                    46.,
                );
                nav_item(
                    col,
                    &faces,
                    &brush,
                    Page::Pause,
                    1,
                    Action::Settings,
                    "Settings",
                    46.,
                );
                nav_item(
                    col,
                    &faces,
                    &brush,
                    Page::Pause,
                    2,
                    Action::Keys,
                    "Controls",
                    46.,
                );
                nav_item(
                    col,
                    &faces,
                    &brush,
                    Page::Pause,
                    3,
                    Action::Quit,
                    "Quit to desktop",
                    46.,
                );
                hints(
                    col,
                    &faces.body,
                    &[("Esc", "resume"), ("↑ ↓", "move"), ("Enter", "select")],
                );
            });
        });

    // Settings: the scene stays live on the left, each row speaks for itself on the right.
    c.spawn((Page::Settings, sheet_root(), GlobalZIndex(50)))
        .with_children(|root| {
            scrim(root);
            column(root, 520., |col| {
                header(
                    col,
                    &faces,
                    "Settings",
                    "Shape how the forest reads on screen.",
                );
                rule(col);
                for i in 0..OPTIONS.len() {
                    option_row(col, &faces, &brush, i);
                }
                col.spawn(Node {
                    width: percent(100),
                    height: px(1),
                    margin: UiRect::vertical(px(8)),
                    ..default()
                })
                .insert(BackgroundGradient(vec![Gradient::Linear(
                    LinearGradient::to_right(vec![
                        ColorStop::new(Color::srgba(0.80, 0.46, 0.26, 0.32), percent(0.)),
                        ColorStop::new(Color::NONE, percent(100.)),
                    ]),
                )]));
                nav_item(
                    col,
                    &faces,
                    &brush,
                    Page::Settings,
                    OPTIONS.len(),
                    Action::Defaults,
                    "Restore defaults",
                    30.,
                );
                nav_item(
                    col,
                    &faces,
                    &brush,
                    Page::Settings,
                    OPTIONS.len() + 1,
                    Action::Back,
                    "Back",
                    30.,
                );
                hints(
                    col,
                    &faces.body,
                    &[("↑ ↓", "setting"), ("← →", "change"), ("Esc", "back")],
                );
            });
            tooltip(root, &faces);
        });

    c.spawn((Page::Keys, sheet_root(), GlobalZIndex(50)))
        .with_children(|root| {
            scrim(root);
            column(root, 840., |col| {
                header(
                    col,
                    &faces,
                    "Controls",
                    "Everything the expedition answers to.",
                );
                rule(col);
                col.spawn(Node {
                    width: percent(100),
                    column_gap: px(64),
                    align_items: AlignItems::FlexStart,
                    ..default()
                })
                .with_children(|cols| {
                    cols.spawn(Node {
                        flex_grow: 1.,
                        flex_direction: FlexDirection::Column,
                        row_gap: px(2),
                        ..default()
                    })
                    .with_children(|col| {
                        group_label(col, &faces.body, "ON FOOT");
                        for (label, keys) in ON_FOOT {
                            binding(col, &faces.body, label, keys);
                        }
                    });
                    cols.spawn(Node {
                        flex_grow: 1.,
                        flex_direction: FlexDirection::Column,
                        row_gap: px(2),
                        ..default()
                    })
                    .with_children(|col| {
                        group_label(col, &faces.body, "INTERFACE");
                        for (label, keys) in INTERFACE {
                            binding(col, &faces.body, label, keys);
                        }
                        col.spawn(Node {
                            height: px(12),
                            ..default()
                        });
                        group_label(col, &faces.body, "VIEWPOINTS");
                        for (label, keys) in VIEWPOINTS {
                            binding(col, &faces.body, label, keys);
                        }
                    });
                });
                hints(col, &faces.body, &[("Esc", "back"), ("Enter", "select")]);
            });
        });
}
struct Faces {
    body: Handle<Font>,
    display: Handle<Font>,
}
fn load_faces(fonts: &mut Assets<Font>) -> Faces {
    let dir = std::env::var_os("WINDIR").map(std::path::PathBuf::from);
    let mut load = |name: &str| -> Option<Handle<Font>> {
        let path = dir.as_ref()?.join("Fonts").join(name);
        let bytes = std::fs::read(path).ok()?;
        Font::try_from_bytes(bytes).ok().map(|f| fonts.add(f))
    };
    let body = load("segoeui.ttf").unwrap_or_default();
    let display = load("segoeuib.ttf").unwrap_or_else(|| body.clone());
    Faces { body, display }
}
fn ivory() -> Color {
    Color::srgb(0.952, 0.937, 0.886)
}
fn ivory_dim() -> Color {
    Color::srgb(0.706, 0.706, 0.667)
}
fn rust_light() -> Color {
    Color::srgb(0.804, 0.463, 0.263)
}
fn rust_dim() -> Color {
    Color::srgba(0.804, 0.463, 0.263, 0.78)
}
fn ink_color() -> Color {
    Color::WHITE
}
fn ink_soft() -> Color {
    Color::srgba(1., 0.95, 0.88, 0.74)
}
fn unavailable() -> Color {
    Color::srgba(0.62, 0.62, 0.59, 0.46)
}
fn track_off() -> Color {
    Color::srgba(1., 1., 1., 0.14)
}
fn sheet_root() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        padding: UiRect {
            left: px(76),
            right: px(56),
            top: px(40),
            bottom: px(40),
        },
        align_items: AlignItems::Center,
        ..default()
    }
}
fn column(
    parent: &mut ChildSpawnerCommands,
    width: f32,
    build: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn(Node {
            width: px(width),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .with_children(build);
}
fn scrim(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
            ColorStop::new(Color::srgba(0.030, 0.036, 0.031, 0.95), percent(0.)),
            ColorStop::new(Color::srgba(0.026, 0.032, 0.028, 0.90), percent(26.)),
            ColorStop::new(Color::srgba(0.024, 0.030, 0.026, 0.62), percent(44.)),
            ColorStop::new(Color::srgba(0.020, 0.026, 0.023, 0.16), percent(62.)),
            ColorStop::new(Color::NONE, percent(78.)),
        ]))]),
    ));
    parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_bottom(vec![
            ColorStop::new(Color::srgba(0., 0., 0., 0.20), percent(0.)),
            ColorStop::new(Color::NONE, percent(32.)),
            ColorStop::new(Color::srgba(0., 0., 0., 0.30), percent(100.)),
        ]))]),
    ));
}
fn hash(n: u32) -> f32 {
    let mut h = n.wrapping_mul(747796405).wrapping_add(2891336453);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277803737);
    h = (h >> 22) ^ h;
    (h & 0xffffff) as f32 / 0xffffff as f32
}
fn noise1(x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let a = hash(i as i32 as u32);
    let b = hash((i as i32 as u32).wrapping_add(1));
    a + (b - a) * f * f * (3. - 2. * f)
}
fn noise2(x: f32, y: f32) -> f32 {
    noise1(x + noise1(y * 1.7 + 4.3) * 3.1)
}
fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
// A dry-brush stroke: ragged ends, bristle gaps along its length, and thin paint.
fn brush_texture(images: &mut Assets<Image>) -> Handle<Image> {
    const W: u32 = 384;
    const H: u32 = 64;
    let mut data = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        let v = y as f32 / (H - 1) as f32;
        for x in 0..W {
            let u = x as f32 / (W - 1) as f32;
            let ragged = 0.028 + 0.06 * noise1(v * 9. + 3.7);
            let ramp = smooth(0., ragged, u) * (1. - smooth(1. - ragged, 1., u));
            let bristle = noise1(v * 36. + 11.);
            let body = smooth(0.12, 0.58, bristle) * (1. - 0.35 * ((v - 0.5).abs() * 2.).powf(2.));
            let grain = noise2(u * 30., v * 15.);
            let holes = 0.5 + 0.5 * smooth(0.2, 0.58, grain);
            let a = (ramp * (0.48 + 0.52 * body * holes)).clamp(0., 1.);
            let shade = 0.84 + 0.16 * noise2(u * 5., v * 7.);
            data.extend_from_slice(&[
                (153. * shade) as u8,
                (55. * shade) as u8,
                (25. * shade) as u8,
                (a * 255.) as u8,
            ]);
        }
    }
    images.add(Image::new(
        Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ))
}
fn brush_stroke(
    parent: &mut ChildSpawnerCommands,
    brush: &Handle<Image>,
    page: Page,
    index: usize,
) {
    parent.spawn((
        Brush { page, index },
        ImageNode {
            image: brush.clone(),
            color: Color::WHITE.with_alpha(0.),
            ..default()
        },
        UiTransform::from_rotation(Rot2::radians(-0.006)),
        Node {
            position_type: PositionType::Absolute,
            left: px(-14),
            right: px(-14),
            top: px(-4),
            bottom: px(-4),
            ..default()
        },
    ));
}
fn header(parent: &mut ChildSpawnerCommands, faces: &Faces, title: &str, subtitle: &str) {
    parent.spawn((
        Text::new("NĒSOS  ·  EXPEDITION"),
        TextFont {
            font: faces.body.clone(),
            font_size: 10.5,
            ..default()
        },
        TextColor(rust_dim()),
    ));
    parent.spawn((
        Text::new(title),
        TextFont {
            font: faces.display.clone(),
            font_size: 44.,
            ..default()
        },
        TextColor(ivory()),
        Node {
            margin: UiRect::top(px(4)),
            ..default()
        },
    ));
    parent.spawn((
        Text::new(subtitle),
        TextFont {
            font: faces.body.clone(),
            font_size: 13.,
            ..default()
        },
        TextColor(ivory_dim()),
        Node {
            margin: UiRect::top(px(8)),
            ..default()
        },
    ));
}
fn rule(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Node {
            width: px(56),
            height: px(2),
            margin: UiRect {
                top: px(18),
                bottom: px(14),
                ..default()
            },
            ..default()
        },
        BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
            ColorStop::new(Color::srgba(0.804, 0.463, 0.263, 0.92), percent(0.)),
            ColorStop::new(Color::NONE, percent(100.)),
        ]))]),
    ));
}
fn tooltip(parent: &mut ChildSpawnerCommands, faces: &Faces) {
    parent
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: percent(53),
            top: px(150),
            width: px(330),
            flex_direction: FlexDirection::Column,
            row_gap: px(9),
            ..default()
        })
        .with_children(|t| {
            t.spawn((
                Node {
                    width: px(36),
                    height: px(2),
                    ..default()
                },
                BackgroundColor(rust_dim()),
            ));
            t.spawn((
                TipTitle,
                Text::new("Display"),
                TextFont {
                    font: faces.display.clone(),
                    font_size: 19.,
                    ..default()
                },
                TextColor(ivory()),
            ));
            t.spawn((
                TipValue,
                Text::new(""),
                TextFont {
                    font: faces.body.clone(),
                    font_size: 11.,
                    ..default()
                },
                TextColor(rust_dim()),
            ));
            t.spawn((
                TipBody,
                Text::new(""),
                TextFont {
                    font: faces.body.clone(),
                    font_size: 13.,
                    line_height: bevy::text::LineHeight::RelativeToFont(1.55),
                    ..default()
                },
                TextColor(ivory_dim()),
                Node {
                    max_width: px(300),
                    ..default()
                },
            ));
        });
}
fn keycap(parent: &mut ChildSpawnerCommands, face: &Handle<Font>, key: &str) {
    parent
        .spawn((
            Node {
                height: px(20),
                min_width: px(22),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                padding: UiRect::horizontal(px(6)),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(Color::srgba(1., 1., 1., 0.05)),
            BorderColor::all(Color::srgba(1., 1., 1., 0.13)),
            BorderRadius::all(px(4)),
        ))
        .with_children(|cap| {
            cap.spawn((
                Text::new(key),
                TextFont {
                    font: face.clone(),
                    font_size: 10.5,
                    ..default()
                },
                TextColor(ivory()),
            ));
        });
}
fn hints(parent: &mut ChildSpawnerCommands, face: &Handle<Font>, pairs: &[(&str, &str)]) {
    parent
        .spawn(Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(18),
            row_gap: px(6),
            align_items: AlignItems::Center,
            margin: UiRect::top(px(18)),
            ..default()
        })
        .with_children(|row| {
            for (key, label) in pairs {
                row.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                    ..default()
                })
                .with_children(|pair| {
                    keycap(pair, face, key);
                    pair.spawn((
                        Text::new(*label),
                        TextFont {
                            font: face.clone(),
                            font_size: 11.5,
                            ..default()
                        },
                        TextColor(ivory_dim()),
                    ));
                });
            }
        });
}
fn row_node(height: f32) -> Node {
    Node {
        width: percent(100),
        height: px(height),
        align_items: AlignItems::Center,
        column_gap: px(12),
        padding: UiRect::horizontal(px(16)),
        ..default()
    }
}
fn nav_item(
    parent: &mut ChildSpawnerCommands,
    faces: &Faces,
    brush: &Handle<Image>,
    page: Page,
    index: usize,
    action: Action,
    label: &str,
    height: f32,
) {
    parent
        .spawn((Button, action, Nav { page, index }, row_node(height)))
        .with_children(|row| {
            brush_stroke(row, brush, page, index);
            row.spawn((
                Text::new(format!("{:02}", index + 1)),
                TextFont {
                    font: faces.body.clone(),
                    font_size: 10.5,
                    ..default()
                },
                TextColor(rust_dim()),
            ));
            row.spawn((
                InkText { page, index },
                Text::new(label),
                TextFont {
                    font: faces.body.clone(),
                    font_size: 16.5,
                    ..default()
                },
                TextColor(ivory()),
            ));
        });
}
fn row_label(row: &mut ChildSpawnerCommands, faces: &Faces, index: usize, name: &str) {
    row.spawn((
        InkText {
            page: Page::Settings,
            index,
        },
        Text::new(name),
        TextFont {
            font: faces.body.clone(),
            font_size: 14.5,
            ..default()
        },
        TextColor(ivory()),
        Node {
            flex_grow: 1.,
            ..default()
        },
    ));
}
fn option_row(
    parent: &mut ChildSpawnerCommands,
    faces: &Faces,
    brush: &Handle<Image>,
    index: usize,
) {
    let (name, choices) = OPTIONS[index];
    if index == 0 {
        parent
            .spawn((
                Button,
                Action::Option(0),
                Nav {
                    page: Page::Settings,
                    index,
                },
                row_node(36.),
            ))
            .with_children(|row| {
                brush_stroke(row, brush, Page::Settings, index);
                row_label(row, faces, index, name);
                row.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(16),
                    ..default()
                })
                .with_children(|segs| {
                    for (choice, label) in choices.iter().enumerate() {
                        segs.spawn((
                            Button,
                            Action::Set(index, choice),
                            Segment {
                                option: index,
                                choice,
                            },
                            Nav {
                                page: Page::Settings,
                                index,
                            },
                            Text::new(*label),
                            TextFont {
                                font: faces.body.clone(),
                                font_size: 12.5,
                                ..default()
                            },
                            TextColor(ivory_dim()),
                            Node {
                                padding: UiRect::axes(px(2), px(4)),
                                ..default()
                            },
                        ));
                    }
                });
            });
        return;
    }
    if matches!(index, 1 | 3 | 9) {
        parent
            .spawn((
                Button,
                Action::Option(index),
                Nav {
                    page: Page::Settings,
                    index,
                },
                row_node(36.),
            ))
            .with_children(|row| {
                brush_stroke(row, brush, Page::Settings, index);
                row_label(row, faces, index, name);
                row.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(9),
                    ..default()
                })
                .with_children(|toggle| {
                    toggle
                        .spawn((
                            Switch { option: index },
                            Node {
                                width: px(38),
                                height: px(20),
                                align_items: AlignItems::Center,
                                padding: UiRect::horizontal(px(3)),
                                border: UiRect::all(px(1)),
                                ..default()
                            },
                            BackgroundColor(track_off()),
                            BorderColor::all(Color::NONE),
                            BorderRadius::all(px(10)),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                Knob { option: index },
                                Node {
                                    width: px(12),
                                    height: px(12),
                                    ..default()
                                },
                                BackgroundColor(ivory_dim()),
                                BorderRadius::all(px(6)),
                            ));
                        });
                    toggle.spawn((
                        ValueText { option: index },
                        Text::new(choices[0]),
                        TextFont {
                            font: faces.body.clone(),
                            font_size: 11.5,
                            ..default()
                        },
                        TextColor(ivory_dim()),
                        Node {
                            width: px(26),
                            ..default()
                        },
                    ));
                });
            });
        return;
    }
    parent
        .spawn((
            Button,
            Action::Option(index),
            Nav {
                page: Page::Settings,
                index,
            },
            row_node(36.),
        ))
        .with_children(|row| {
            brush_stroke(row, brush, Page::Settings, index);
            row_label(row, faces, index, name);
            row.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(7),
                ..default()
            })
            .with_children(|value| {
                for glyph in ["‹", "›"] {
                    if glyph == "›" {
                        value.spawn((
                            ValueText { option: index },
                            Text::new(choices[0]),
                            TextFont {
                                font: faces.body.clone(),
                                font_size: 13.,
                                ..default()
                            },
                            TextColor(ivory_dim()),
                        ));
                    }
                    value.spawn((
                        Text::new(glyph),
                        TextFont {
                            font: faces.body.clone(),
                            font_size: 12.,
                            ..default()
                        },
                        TextColor(Color::srgba(0.804, 0.463, 0.263, 0.55)),
                    ));
                }
            });
        });
}
fn group_label(parent: &mut ChildSpawnerCommands, face: &Handle<Font>, label: &str) {
    parent.spawn((
        Text::new(label),
        TextFont {
            font: face.clone(),
            font_size: 10.,
            ..default()
        },
        TextColor(rust_dim()),
        Node {
            margin: UiRect::axes(px(0), px(5)),
            ..default()
        },
    ));
}
fn binding(parent: &mut ChildSpawnerCommands, face: &Handle<Font>, label: &str, keys: &[&str]) {
    parent
        .spawn(Node {
            width: percent(100),
            height: px(25),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            column_gap: px(10),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont {
                    font: face.clone(),
                    font_size: 12.5,
                    ..default()
                },
                TextColor(ivory()),
            ));
            row.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(4),
                ..default()
            })
            .with_children(|caps| {
                for key in keys {
                    keycap(caps, face, key);
                }
            });
        });
}
fn paint(
    menu: Res<Menu>,
    focus: Res<Focus>,
    mut brushes: Query<(&Brush, &mut ImageNode)>,
    mut ink: Query<(&InkText, &mut TextColor), Without<Segment>>,
    mut segments: Query<(&Segment, &mut TextColor), Without<InkText>>,
    mut affordance: Query<&Interaction, With<Affordance>>,
    mut affordance_bg: Query<&mut BackgroundColor, (With<Affordance>, Without<Segment>)>,
) {
    let page = menu.page;
    let focus = focus.0;
    for (b, mut node) in &mut brushes {
        let target = if b.page == page && b.index == focus {
            1.
        } else {
            0.
        };
        let a = node.color.alpha();
        let next = a + (target - a) * 0.24;
        if (next - a).abs() > 0.002 {
            node.color = Color::WHITE.with_alpha(next);
        }
    }
    for (t, mut color) in &mut ink {
        let on = t.page == page && t.index == focus;
        let c = if on { ink_color() } else { ivory() };
        if color.0 != c {
            color.0 = c;
        }
    }
    let fullscreen = menu.values[0] == 2;
    for (s, mut color) in &mut segments {
        let focused = page == Page::Settings && focus == s.option;
        let chosen = menu.values[s.option] == s.choice;
        let locked = s.option == 0 && s.choice < 2 && fullscreen;
        let c = if locked {
            unavailable()
        } else if chosen {
            if focused { ink_color() } else { ivory() }
        } else if focused {
            ink_soft()
        } else {
            ivory_dim()
        };
        if color.0 != c {
            color.0 = c;
        }
    }
    for interaction in &mut affordance {
        let hot = *interaction != Interaction::None;
        let fill = if hot {
            Color::srgba(0.804, 0.463, 0.263, 0.20)
        } else {
            Color::srgba(0.030, 0.036, 0.031, 0.42)
        };
        if let Ok(mut bg) = affordance_bg.single_mut() {
            if bg.0 != fill {
                bg.0 = fill;
            }
        }
    }
}
// Value labels follow the stored settings, and pick up ink while their row is under the brush.
fn sync_values(
    menu: Res<Menu>,
    focus: Res<Focus>,
    mut values: Query<(&ValueText, &mut Text, &mut TextColor)>,
) {
    for (v, mut text, mut color) in &mut values {
        let label = OPTIONS[v.option].1[menu.values[v.option]];
        if text.as_str() != label {
            *text = Text::new(label);
        }
        let on = menu.page == Page::Settings && focus.0 == v.option;
        let c = if on { ink_color() } else { ivory_dim() };
        if color.0 != c {
            color.0 = c;
        }
    }
}
fn sync_switches(
    menu: Res<Menu>,
    mut tracks: Query<(&Switch, &mut Node, &mut BackgroundColor), Without<Knob>>,
    mut knobs: Query<(&Knob, &mut BackgroundColor), Without<Switch>>,
) {
    for (s, mut node, mut bg) in &mut tracks {
        let on = menu.values[s.option] == 1;
        let jc = if on {
            JustifyContent::FlexEnd
        } else {
            JustifyContent::FlexStart
        };
        if node.justify_content != jc {
            node.justify_content = jc;
        }
        let fill = if on { rust_light() } else { track_off() };
        if bg.0 != fill {
            bg.0 = fill;
        }
    }
    for (k, mut bg) in &mut knobs {
        let on = menu.values[k.option] == 1;
        let fill = if on { ivory() } else { ivory_dim() };
        if bg.0 != fill {
            bg.0 = fill;
        }
    }
}
// The right-hand note always describes the setting currently under the brush.
fn sync_tips(
    menu: Res<Menu>,
    focus: Res<Focus>,
    mut tips: ParamSet<(
        Query<&mut Text, With<TipTitle>>,
        Query<&mut Text, With<TipValue>>,
        Query<&mut Text, With<TipBody>>,
    )>,
) {
    if menu.page != Page::Settings {
        return;
    }
    let i = focus.0.min(OPTIONS.len() + 1);
    let fullscreen = menu.values[0] == 2;
    let (name, value, body) = if i < OPTIONS.len() {
        let (name, choices) = OPTIONS[i];
        let body = if i == 0 && fullscreen {
            "Borderless fullscreen fills this display. Window sizes are greyed out until you select Fullscreen again or press F11."
        } else {
            TIPS[i]
        };
        (
            name,
            format!("Current  ·  {}", choices[menu.values[i]]),
            body,
        )
    } else {
        let (name, body) = EXTRA[i - OPTIONS.len()];
        (name, String::new(), body)
    };
    if let Ok(mut t) = tips.p0().single_mut() {
        if t.as_str() != name {
            *t = Text::new(name);
        }
    }
    if let Ok(mut t) = tips.p1().single_mut() {
        if t.as_str() != value {
            *t = Text::new(value);
        }
    }
    if let Ok(mut t) = tips.p2().single_mut() {
        if t.as_str() != body {
            *t = Text::new(body);
        }
    }
}
fn input(
    mut menu: ResMut<Menu>,
    mut focus: ResMut<Focus>,
    keys: Res<ButtonInput<KeyCode>>,
    mut hits: Query<(&Interaction, &Action, Option<&Nav>), Changed<Interaction>>,
    mut exit: MessageWriter<AppExit>,
    session: Res<Session>,
    mut last: Local<u32>,
) {
    let mut action = None;
    for (i, a, nav) in &mut hits {
        if let Some(nav) = nav {
            if *i != Interaction::None && nav.page == menu.page {
                focus.0 = nav.index;
            }
        }
        if *i == Interaction::Pressed {
            action = Some(*a);
        }
    }

    let rows = menu.rows();
    if rows > 0 {
        if focus.0 >= rows {
            focus.0 = rows - 1;
        }
        if keys.just_pressed(KeyCode::ArrowDown) {
            focus.0 = (focus.0 + 1) % rows;
        }
        if keys.just_pressed(KeyCode::ArrowUp) {
            focus.0 = (focus.0 + rows - 1) % rows;
        }
        if keys.just_pressed(KeyCode::Tab) {
            let back = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
            focus.0 = if back {
                (focus.0 + rows - 1) % rows
            } else {
                (focus.0 + 1) % rows
            };
        }
    }

    let mut dirty = false;
    if menu.page == Page::Settings && focus.0 < OPTIONS.len() {
        let i = focus.0;
        let step = if keys.just_pressed(KeyCode::ArrowLeft) {
            -1
        } else if keys.just_pressed(KeyCode::ArrowRight) {
            1
        } else {
            0
        };
        if step != 0 {
            if i == 8 {
                let next = (menu.values[8] as isize + step).rem_euclid(4) as usize;
                preset(&mut menu.values, next);
                dirty = true;
            } else if let Some(choice) = next_choice(&menu, i, step) {
                menu.values[i] = if i == 0 && choice == 2 && menu.values[0] == 2 {
                    0
                } else {
                    choice
                };
                if (1..5).contains(&i) || i == 10 {
                    menu.values[8] = 3;
                }
                dirty = true;
            }
        }
    }

    if keys.just_pressed(KeyCode::Escape) {
        action = Some(match menu.page {
            Page::Play => Action::Open,
            Page::Pause => Action::Resume,
            Page::Settings | Page::Keys => Action::Back,
        });
    }
    if keys.just_pressed(KeyCode::F1) {
        action = Some(Action::Option(7))
    }
    if keys.just_pressed(KeyCode::F11) {
        menu.values[0] = if menu.values[0] == 2 { 0 } else { 2 };
    } else if keys.just_pressed(KeyCode::F4) {
        if menu.values[0] == 2 {
            menu.values[0] = 0;
            dirty = true;
        } else {
            action = Some(Action::Option(0));
        }
    }
    if session.smoke && session.samples != *last && std::env::args().any(|a| a == "--menu") {
        *last = session.samples;
        action = match *last {
            5 => Some(Action::Open),
            7 => Some(Action::Settings),
            9 => Some(Action::Option(9)),
            11 => Some(Action::Option(0)),
            13 => Some(Action::Option(0)),
            16 => Some(Action::Option(0)),
            17 => Some(Action::Back),
            19 => Some(Action::Resume),
            _ => None,
        };
    }
    if session.smoke && session.samples != *last && std::env::args().any(|a| a == "--controls") {
        *last = session.samples;
        action = match *last {
            5 => Some(Action::Open),
            7 => Some(Action::Keys),
            _ => None,
        };
    }
    let enter = keys.just_pressed(KeyCode::Enter)
        || keys.just_pressed(KeyCode::NumpadEnter)
        || keys.just_pressed(KeyCode::Space);
    if action.is_none() && enter {
        action = match menu.page {
            Page::Play => None,
            Page::Pause => Some(match focus.0 {
                0 => Action::Resume,
                1 => Action::Settings,
                2 => Action::Keys,
                _ => Action::Quit,
            }),
            Page::Settings if focus.0 < OPTIONS.len() => Some(Action::Option(focus.0)),
            Page::Settings if focus.0 == OPTIONS.len() => Some(Action::Defaults),
            Page::Settings => Some(Action::Back),
            Page::Keys => Some(Action::Back),
        };
    }
    if let Some(action) = action {
        match action {
            Action::Open => {
                menu.page = Page::Pause;
                focus.0 = 0;
            }
            Action::Back => {
                menu.page = Page::Pause;
                focus.0 = 1;
            }
            Action::Settings => {
                menu.page = Page::Settings;
                focus.0 = 0;
            }
            Action::Keys => {
                menu.page = Page::Keys;
                focus.0 = 0;
            }
            Action::Resume => {
                menu.page = Page::Play;
                focus.0 = 0;
            }
            Action::Quit => {
                exit.write(AppExit::Success);
            }
            Action::Option(8) => {
                let next = if menu.values[8] >= 2 {
                    0
                } else {
                    menu.values[8] + 1
                };
                preset(&mut menu.values, next);
                dirty = true;
            }
            Action::Option(0) => {
                if let Some(choice) = next_choice(&menu, 0, 1) {
                    menu.values[0] = choice;
                    dirty = true;
                }
            }
            Action::Option(i) => {
                if let Some(choice) = next_choice(&menu, i, 1) {
                    menu.values[i] = if i == 0 && choice == 2 && menu.values[0] == 2 {
                        0
                    } else {
                        choice
                    };
                    if (1..5).contains(&i) || i == 10 {
                        menu.values[8] = 3;
                    }
                    dirty = true;
                }
            }
            Action::Set(8, level) => {
                preset(&mut menu.values, level.min(3));
                dirty = true;
            }
            Action::Set(i, choice) => {
                if i < OPTIONS.len() && choice < OPTIONS[i].1.len() && allowed(&menu, i, choice) {
                    menu.values[i] = if i == 0 && choice == 2 && menu.values[0] == 2 {
                        0
                    } else {
                        choice
                    };
                    if (1..5).contains(&i) || i == 10 {
                        menu.values[8] = 3;
                    }
                    dirty = true;
                }
            }
            Action::Defaults => {
                menu.values = DEFAULT;
                dirty = true;
            }
        }
    }
    if dirty && !menu.smoke {
        let data = menu.values.map(|v| v.to_string()).join(" ");
        if let Err(e) = std::fs::write("settings-v3.txt", data) {
            warn!("Settings save failed {e}");
        }
    }
}
// Window sizes cannot be chosen while the display is fullscreen; the fullscreen
// segment stays live so there is always a way back out.
fn allowed(menu: &Menu, option: usize, choice: usize) -> bool {
    !(option == 0 && choice < 2 && menu.values[0] == 2)
}
fn next_choice(menu: &Menu, option: usize, step: isize) -> Option<usize> {
    if option >= OPTIONS.len() {
        return None;
    }
    if option == 0 && menu.values[0] == 2 {
        return Some(0);
    }
    let count = OPTIONS[option].1.len() as isize;
    let mut choice = menu.values[option] as isize;
    for _ in 0..count {
        choice = (choice + step).rem_euclid(count);
        if allowed(menu, option, choice as usize) {
            return Some(choice as usize);
        }
    }
    None
}
fn apply(
    lighting: Res<super::rendering::Lighting>,
    mirror: Single<Entity, With<super::Mirror>>,
    menu: Res<Menu>,
    mut pages: Query<(&Page, &mut Node)>,
    mut win: Single<(&mut Window, &mut CursorOptions)>,
    mut clock: ResMut<Time<Virtual>>,
    mut hud: Single<(&mut Visibility, &mut Hud)>,

    mut waters: ResMut<Assets<super::Water>>,
    mut images: ResMut<Assets<Image>>,
    mut shadow: ResMut<bevy::light::DirectionalLightShadowMap>,

    mut session: ResMut<Session>,
    mut cam: Single<(Entity, &mut ColorGrading, &mut Bloom), With<Player>>,
    mut c: Commands,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let free = menu.stopped() || menu.smoke || keys.pressed(KeyCode::AltLeft);
    if win.1.visible != free {
        win.1.visible = free;
        win.1.grab_mode = if free {
            CursorGrabMode::None
        } else {
            CursorGrabMode::Locked
        };
    }
    if !menu.is_changed()
        && !keys.just_pressed(KeyCode::AltLeft)
        && !keys.just_released(KeyCode::AltLeft)
    {
        return;
    }
    if menu.stopped() {
        clock.pause()
    } else {
        clock.unpause()
    }
    for (page, mut n) in &mut pages {
        n.display = if *page == menu.page && (*page != Page::Play || keys.pressed(KeyCode::AltLeft))
        {
            Display::Flex
        } else {
            Display::None
        };
    }
    let v = menu.values;
    if !menu.is_changed() {
        return;
    }
    let (w, h) = match v[0] {
        0 => (1280, 800),
        1 => (1920, 1200),
        _ => (
            win.0.physical_width().max(4),
            win.0.physical_height().max(4),
        ),
    };
    use bevy::window::{MonitorSelection, WindowMode};
    let mode = if v[0] == 2 {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    };
    if win.0.mode != mode {
        win.0.mode = mode;
    }
    if v[0] != 2 && win.0.resolution.physical_size() != UVec2::new(w, h) {
        win.0.set_maximized(false);
        win.0.resolution.set_physical_resolution(w, h);
    }
    hud.1.0 = v[7] == 2;
    *hud.0 = if v[7] != 0 && !menu.stopped() {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for (_, water) in waters.iter_mut() {
        let divisor = if v[8] == 1 { 2 } else { 4 };
        if let Some(image) = images.get(&water.reflection) {
            let size = bevy::render::render_resource::Extent3d {
                width: w / divisor,
                height: h / divisor,
                depth_or_array_layers: 1,
            };
            if image.texture_descriptor.size != size {
                images.get_mut(&water.reflection).unwrap().resize(size);
            }
        }
    }
    let ultra = v[8] == 1;
    shadow.size = if ultra { 2048 } else { 1024 };
    c.entity(cam.0)
        .insert(if v[2] == 1 { Msaa::Sample4 } else { Msaa::Off });
    super::rendering::quality(&mut c, cam.0, v[2] == 3);
    for camera in [cam.0, *mirror] {
        if ultra || v[2] == 3 {
            c.entity(camera).insert(lighting.environment.clone());
        } else {
            c.entity(camera).remove::<EnvironmentMapLight>();
        }
    }
    if v[2] == 0 {
        c.entity(cam.0)
            .insert(bevy::anti_alias::fxaa::Fxaa::default());
    } else {
        c.entity(cam.0).remove::<bevy::anti_alias::fxaa::Fxaa>();
    }
    use std::io::Write;
    let settings = OPTIONS
        .iter()
        .enumerate()
        .map(|(i, (name, choices))| format!("{name}={}", choices[v[i]]))
        .collect::<Vec<_>>()
        .join(" | ");
    let _ = writeln!(
        session.file,
        "paused={} {settings} | shadow_size={} msaa={} textures=source",
        menu.stopped(),
        shadow.size,
        if v[2] == 1 { 4 } else { 1 }
    );
    use bevy::light::ShadowFilteringMethod;
    c.entity(cam.0).insert(if v[1] == 1 {
        ShadowFilteringMethod::Gaussian
    } else {
        ShadowFilteringMethod::Hardware2x2
    });
    cam.2.intensity = if v[3] == 1 { 0.065 } else { 0. };
    *cam.1 = if v[4] == 1 {
        super::stream::grade()
    } else {
        default()
    };
}

// When scaled, present the smaller 3D target through a full-size UI camera.
fn scale_view(
    menu: Res<Menu>,
    win: Single<&Window>,
    mut player: Single<(Entity, &mut Camera), With<Player>>,
    mut images: ResMut<Assets<Image>>,
    mut c: Commands,
    mut previous: Local<Option<(UVec2, usize)>>,
    mut presentation: Local<Option<(Entity, Entity)>>,
) {
    let size = win.resolution.physical_size();
    let scale = menu.values[10];
    if size.min_element() == 0 || *previous == Some((size, scale)) {
        return;
    }
    *previous = Some((size, scale));
    if let Some((camera, node)) = presentation.take() {
        c.entity(camera).despawn();
        c.entity(node).despawn();
    }
    if scale == 0 {
        player.1.target = default();
        c.entity(player.0).insert(IsDefaultUiCamera);
        return;
    }
    let dims = size * [100, 80, 67][scale] / 100;
    let source = images.add(Image::new_target_texture(
        dims.x.max(1),
        dims.y.max(1),
        bevy::render::render_resource::TextureFormat::bevy_default(),
    ));
    player.1.target = source.clone().into();
    c.entity(player.0).remove::<IsDefaultUiCamera>();
    let camera = c
        .spawn((
            Camera2d,
            Camera {
                order: 1,
                ..default()
            },
            IsDefaultUiCamera,
            bevy::camera::visibility::RenderLayers::none(),
            Msaa::Off,
        ))
        .id();
    let node = c
        .spawn((
            ImageNode::new(source),
            GlobalZIndex(-100),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
        ))
        .id();
    *presentation = Some((camera, node));
}

fn atmosphere(
    mut probes: Query<&mut EnvironmentMapLight>,
    mut weather: ResMut<super::weather::Weather>,
    mut terrain: ResMut<Assets<super::stream::Terrain>>,
    mut menu: ResMut<Menu>,
    time: Res<Time>,
    mut phase: Local<Option<f32>>,
    mut wind_time: Local<f32>,
    mut foliage: ResMut<Assets<super::meadow::Grass>>,
    player: Single<&Transform, (With<Player>, Without<DirectionalLight>)>,
    mut views: Query<&mut DistanceFog>,
    mut sun: Single<(&mut DirectionalLight, &mut Transform)>,
    mut skies: ResMut<Assets<super::horizon::Sky>>,
    mut ridges: ResMut<Assets<super::horizon::Ridge>>,
    mut waters: ResMut<Assets<super::Water>>,
    mut ambient: ResMut<AmbientLight>,
) {
    let t = phase.get_or_insert(if std::env::args().any(|a| a == "--sunset") {
        0.465
    } else {
        0.25
    });
    if (*t >= 0.5) as usize != menu.values[9] {
        *t = if menu.values[9] == 1 { 0.75 } else { 0.25 };
    }
    if !menu.stopped() {
        *t = (*t + time.delta_secs() / 600.).fract();
    }
    if (*t >= 0.5) as usize != menu.values[9] {
        menu.values[9] = (*t >= 0.5) as usize;
    }
    let a = *t * std::f32::consts::TAU;
    let day = ((a.sin() + 0.12) / 0.28).clamp(0., 1.);
    // Advect a broad pressure field past the valley. Solar heating strengthens
    // upslope flow in daylight and cooler air drains downhill at night.
    if !menu.stopped() {
        *wind_time += time.delta_secs();
    }
    let p = player.translation.xz();
    let t = *wind_time;
    let pressure = |q: Vec2| super::world::noise(q.x * 0.003 - t * 0.017, q.y * 0.003 + t * 0.009);
    let slope = |d: Vec2| super::world::height(p.x + d.x, p.y + d.y);
    let gradient = Vec2::new(
        slope(Vec2::X * 6.) - slope(-Vec2::X * 6.),
        slope(Vec2::Y * 6.) - slope(-Vec2::Y * 6.),
    ) / 12.;
    let delta = |d: Vec2| pressure(p - d * 28.) - pressure(p + d * 28.);
    let flow = Vec2::new(0.44, 0.16)
        + Vec2::new(delta(Vec2::X), delta(Vec2::Y)) * 2.3
        + gradient * a.sin() * 0.56;
    let dir_w = flow.normalize_or_zero();
    let shelter = (1. - (slope(-dir_w * 16.) - slope(Vec2::ZERO)).max(0.) * 0.14).max(0.24);
    let speed = flow.length().min(1.35) * shelter * (0.56 + 0.44 * a.sin().max(0.));

    let elevation = a.sin().abs();
    let dir = Vec3::new(a.cos(), 0.26 + elevation * 0.95, -0.73).normalize();
    let (clouds, shadow) = weather.advance(
        if menu.stopped() {
            0.
        } else {
            time.delta_secs()
        },
        flow,
        t,
        dir,
        day,
    );
    for (_, m) in foliage.iter_mut() {
        m.extension.weather = Vec4::new(dir_w.x, dir_w.y, speed, t);
        m.extension.sky_state = shadow;
    }
    for (_, m) in terrain.iter_mut() {
        m.extension.sky_state = shadow;
    }
    sun.0.shadows_enabled = menu.values[1] == 1 && day > 0.12;
    sun.0.illuminance = 400. + day * (3500. + 3350. * elevation);
    sun.0.color = Color::srgb(
        0.54 + day * 0.46,
        0.70 + day * (0.07 + 0.21 * elevation),
        1. - day * 0.38 * (1. - elevation),
    );
    *sun.1 = Transform::from_translation(dir).looking_at(Vec3::ZERO, Vec3::Y);
    ambient.brightness = if probes.is_empty() {
        460. + day * 1100.
    } else {
        380. + day * 820.
    };
    for mut probe in &mut probes {
        probe.intensity = 18. + day * 215.;
    }
    for (_, sky) in skies.iter_mut() {
        sky.lighting = dir.extend(day);
        sky.sky_state = clouds;
    }
    for (_, ridge) in ridges.iter_mut() {
        ridge.lighting = dir.extend(day);
        ridge.sky_state = shadow;
    }
    for (_, w) in waters.iter_mut() {
        w.lighting = dir.extend(day);
        w.sky_state = shadow;
    }
    for mut fog in &mut views {
        let dusk = (1. - elevation) * day;
        fog.color = Color::srgb(
            0.035 + day * 0.695 + dusk * 0.10,
            0.065 + day * 0.745 - dusk * 0.03,
            0.14 + day * 0.75 - dusk * 0.14,
        );
        fog.directional_light_color = Color::srgba(
            1.,
            0.74 + elevation * 0.16,
            0.50 + elevation * 0.24,
            day * (0.10 + 0.22 * (1. - elevation)),
        );
        fog.directional_light_exponent = 6. + elevation * 6.;
        fog.falloff = FogFalloff::Exponential {
            density: 0.013 + 0.030 * (1. - day),
        };
    }
}
