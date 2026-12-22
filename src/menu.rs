use super::{Player, Session};
use bevy::{
    post_process::bloom::Bloom,
    prelude::*,
    render::view::ColorGrading,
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
    ("Anti-aliasing", &["FXAA", "4x MSAA", "Off"]),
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
struct OptionRow;
#[derive(Component)]
struct Chip {
    option: usize,
    choice: usize,
}
#[derive(Component)]
struct ChipText {
    option: usize,
    choice: usize,
}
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
            (input, paint, apply, atmosphere, scale_view)
                .chain()
                .before(super::walk),
        );
}
fn preset(v: &mut [usize; 11], level: usize) {
    v[8] = level;
    v[10] = if level == 2 { 1 } else { 0 };
    let display = v[0];
    v[..5].copy_from_slice(&match level {
        1 => [1, 1, 1, 1, 1],
        2 => [0, 0, 0, 0, 0],
        _ => [0, 1, 0, 1, 1],
    });
    v[0] = display;
}
fn setup(mut c: Commands, session: Res<Session>, mut fonts: ResMut<Assets<Font>>) {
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
    let face = std::env::var_os("WINDIR")
        .and_then(|dir| std::fs::read(std::path::PathBuf::from(dir).join("Fonts/segoeui.ttf")).ok())
        .and_then(|bytes| Font::try_from_bytes(bytes).ok())
        .map(|font| fonts.add(font))
        .unwrap_or_default();
    // On foot: a quiet pause affordance that appears while the cursor is free.
    c.spawn((
        Page::Play,
        Node {
            position_type: PositionType::Absolute,
            left: px(18),
            top: px(16),
            ..default()
        },
        GlobalZIndex(50),
    ))
    .with_children(|root| {
        root.spawn((
            Button,
            Action::Open,
            Nav {
                page: Page::Play,
                index: 0,
            },
            Node {
                height: px(30),
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(px(13)),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.035, 0.03, 0.66)),
            BorderColor::all(Color::srgba(0.88, 0.72, 0.43, 0.28)),
            BorderRadius::all(px(15)),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new("Esc  ·  Pause"),
                TextFont {
                    font: face.clone(),
                    font_size: 12.,
                    ..default()
                },
                TextColor(cream()),
            ));
        });
    });

    c.spawn((Page::Pause, sheet_root(), GlobalZIndex(50)))
        .with_children(|root| {
            scrim(root);
            card(root, 360., |card| {
                header(
                    card,
                    &face,
                    "NĒSOS · EXPEDITION",
                    "Paused",
                    "The valley holds its breath.",
                    true,
                );
                rule(card);
                menu_button(card, &face, Page::Pause, 0, Action::Resume, "Resume", 40.);
                menu_button(
                    card,
                    &face,
                    Page::Pause,
                    1,
                    Action::Settings,
                    "Settings",
                    40.,
                );
                menu_button(card, &face, Page::Pause, 2, Action::Keys, "Controls", 40.);
                menu_button(
                    card,
                    &face,
                    Page::Pause,
                    3,
                    Action::Quit,
                    "Quit to desktop",
                    40.,
                );
                hints(
                    card,
                    &face,
                    &[("Esc", "resume"), ("↑ ↓", "navigate"), ("Enter", "select")],
                );
            });
        });

    // Settings: every value is a visible, directly selectable choice.
    c.spawn((Page::Settings, sheet_root(), GlobalZIndex(50)))
        .with_children(|root| {
            scrim(root);
            card(root, 660., |card| {
                header(
                    card,
                    &face,
                    "NĒSOS · EXPEDITION",
                    "Settings",
                    "Shape how the forest reads on screen.",
                    false,
                );
                rule(card);
                for i in 0..OPTIONS.len() {
                    option_row(card, &face, i);
                }
                rule(card);
                menu_button(
                    card,
                    &face,
                    Page::Settings,
                    OPTIONS.len(),
                    Action::Defaults,
                    "Restore defaults",
                    30.,
                );
                menu_button(
                    card,
                    &face,
                    Page::Settings,
                    OPTIONS.len() + 1,
                    Action::Back,
                    "Back",
                    30.,
                );
                hints(
                    card,
                    &face,
                    &[("↑ ↓", "row"), ("← →", "change"), ("Esc", "back")],
                );
            });
        });

    c.spawn((Page::Keys, sheet_root(), GlobalZIndex(50)))
        .with_children(|root| {
            scrim(root);
            card(root, 780., |card| {
                header(
                    card,
                    &face,
                    "NĒSOS · EXPEDITION",
                    "Controls",
                    "Everything the expedition answers to.",
                    false,
                );
                rule(card);
                card.spawn(Node {
                    width: percent(100),
                    column_gap: px(28),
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
                        group_label(col, &face, "ON FOOT");
                        for (label, keys) in ON_FOOT {
                            binding(col, &face, label, keys);
                        }
                    });
                    cols.spawn(Node {
                        flex_grow: 1.,
                        flex_direction: FlexDirection::Column,
                        row_gap: px(2),
                        ..default()
                    })
                    .with_children(|col| {
                        group_label(col, &face, "INTERFACE");
                        for (label, keys) in INTERFACE {
                            binding(col, &face, label, keys);
                        }
                        col.spawn(Node {
                            height: px(10),
                            ..default()
                        });
                        group_label(col, &face, "VIEWPOINTS");
                        for (label, keys) in VIEWPOINTS {
                            binding(col, &face, label, keys);
                        }
                    });
                });
                rule(card);
                hints(card, &face, &[("Esc", "back"), ("Enter", "select")]);
            });
        });
}
fn cream() -> Color {
    Color::srgb(0.94, 0.93, 0.86)
}
fn muted() -> Color {
    Color::srgb(0.63, 0.68, 0.63)
}
fn accent() -> Color {
    Color::srgb(0.88, 0.72, 0.43)
}
fn ink() -> Color {
    Color::srgb(0.07, 0.08, 0.065)
}
fn row_idle() -> Color {
    Color::srgba(1., 1., 1., 0.03)
}
fn row_focus() -> Color {
    Color::srgba(0.88, 0.72, 0.43, 0.13)
}
fn chip_idle() -> Color {
    Color::srgba(1., 1., 1., 0.045)
}
fn chip_hover() -> Color {
    Color::srgba(1., 1., 1., 0.11)
}
fn chip_on() -> Color {
    Color::srgba(0.88, 0.72, 0.43, 0.94)
}
fn edge() -> Color {
    Color::srgba(0.88, 0.72, 0.43, 0.30)
}
fn sheet_root() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}
fn scrim(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_bottom(vec![
            ColorStop::new(Color::srgba(0.015, 0.028, 0.022, 0.55), percent(0.)),
            ColorStop::new(Color::srgba(0.006, 0.012, 0.010, 0.78), percent(100.)),
        ]))]),
    ));
}
fn card(
    parent: &mut ChildSpawnerCommands,
    width: f32,
    build: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn((
            Node {
                width: px(width),
                padding: UiRect::all(px(24)),
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_bottom(vec![
                ColorStop::new(Color::srgba(0.075, 0.094, 0.078, 0.96), percent(0.)),
                ColorStop::new(Color::srgba(0.038, 0.050, 0.042, 0.975), percent(100.)),
            ]))]),
            BorderColor::all(Color::srgba(0.88, 0.72, 0.43, 0.16)),
            BorderRadius::all(px(14)),
            BoxShadow::new(Color::srgba(0., 0., 0., 0.5), px(0), px(16), px(4), px(40)),
        ))
        .with_children(build);
}
fn header(
    parent: &mut ChildSpawnerCommands,
    face: &Handle<Font>,
    eyebrow: &str,
    title: &str,
    subtitle: &str,
    center: bool,
) {
    let align = if center {
        AlignSelf::Center
    } else {
        AlignSelf::FlexStart
    };
    parent.spawn((
        Text::new(eyebrow),
        TextFont {
            font: face.clone(),
            font_size: 10.5,
            ..default()
        },
        TextColor(accent()),
        Node {
            align_self: align,
            ..default()
        },
    ));
    parent.spawn((
        Text::new(title),
        TextFont {
            font: face.clone(),
            font_size: 28.,
            ..default()
        },
        TextColor(cream()),
        Node {
            align_self: align,
            margin: UiRect::top(px(2)),
            ..default()
        },
    ));
    parent.spawn((
        Text::new(subtitle),
        TextFont {
            font: face.clone(),
            font_size: 12.5,
            ..default()
        },
        TextColor(muted()),
        Node {
            align_self: align,
            margin: UiRect::top(px(2)),
            ..default()
        },
    ));
}
fn rule(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Node {
            width: percent(100),
            height: px(1),
            margin: UiRect::vertical(px(10)),
            ..default()
        },
        BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
            ColorStop::new(Color::NONE, percent(0.)),
            ColorStop::new(Color::srgba(0.88, 0.72, 0.43, 0.30), percent(50.)),
            ColorStop::new(Color::NONE, percent(100.)),
        ]))]),
    ));
}
fn keycap(parent: &mut ChildSpawnerCommands, face: &Handle<Font>, key: &str) {
    parent
        .spawn((
            Node {
                height: px(21),
                min_width: px(24),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                padding: UiRect::horizontal(px(7)),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(Color::srgba(1., 1., 1., 0.055)),
            BorderColor::all(Color::srgba(1., 1., 1., 0.14)),
            BorderRadius::all(px(5)),
        ))
        .with_children(|cap| {
            cap.spawn((
                Text::new(key),
                TextFont {
                    font: face.clone(),
                    font_size: 11.,
                    ..default()
                },
                TextColor(cream()),
            ));
        });
}
fn hints(parent: &mut ChildSpawnerCommands, face: &Handle<Font>, pairs: &[(&str, &str)]) {
    parent
        .spawn(Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(14),
            row_gap: px(6),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            margin: UiRect::top(px(10)),
            ..default()
        })
        .with_children(|row| {
            for (key, label) in pairs {
                row.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(5),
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
                        TextColor(muted()),
                    ));
                });
            }
        });
}
fn menu_button(
    parent: &mut ChildSpawnerCommands,
    face: &Handle<Font>,
    page: Page,
    index: usize,
    action: Action,
    label: &str,
    height: f32,
) {
    parent
        .spawn((
            Button,
            action,
            Nav { page, index },
            Node {
                width: percent(100),
                height: px(height),
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(px(14)),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(row_idle()),
            BorderColor::all(Color::NONE),
            BorderRadius::all(px(8)),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(label),
                TextFont {
                    font: face.clone(),
                    font_size: 14.,
                    ..default()
                },
                TextColor(cream()),
            ));
        });
}
fn option_row(parent: &mut ChildSpawnerCommands, face: &Handle<Font>, index: usize) {
    let (name, choices) = OPTIONS[index];
    parent
        .spawn((
            OptionRow,
            Nav {
                page: Page::Settings,
                index,
            },
            Node {
                width: percent(100),
                height: px(29),
                align_items: AlignItems::Center,
                column_gap: px(10),
                padding: UiRect::horizontal(px(10)),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(Color::NONE),
            BorderColor::all(Color::NONE),
            BorderRadius::all(px(7)),
        ))
        .with_children(|row| {
            row.spawn((
                Text::new(name),
                TextFont {
                    font: face.clone(),
                    font_size: 13.5,
                    ..default()
                },
                TextColor(cream()),
                Node {
                    width: px(172),
                    flex_shrink: 0.,
                    ..default()
                },
            ));
            row.spawn(Node {
                flex_grow: 1.,
                column_gap: px(4),
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|chips| {
                for (choice, label) in choices.iter().enumerate() {
                    chips
                        .spawn((
                            Button,
                            Action::Set(index, choice),
                            Chip {
                                option: index,
                                choice,
                            },
                            Nav {
                                page: Page::Settings,
                                index,
                            },
                            Node {
                                height: px(22),
                                min_width: px(30),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                padding: UiRect::horizontal(px(8)),
                                border: UiRect::all(px(1)),
                                ..default()
                            },
                            BackgroundColor(chip_idle()),
                            BorderColor::all(Color::NONE),
                            BorderRadius::all(px(5)),
                        ))
                        .with_children(|chip| {
                            chip.spawn((
                                Text::new(*label),
                                TextFont {
                                    font: face.clone(),
                                    font_size: 11.5,
                                    ..default()
                                },
                                TextColor(muted()),
                                ChipText {
                                    option: index,
                                    choice,
                                },
                            ));
                        });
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
        TextColor(Color::srgba(0.88, 0.72, 0.43, 0.78)),
        Node {
            margin: UiRect::axes(px(0), px(4)),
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
                TextColor(cream()),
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
    mut rows: Query<
        (&Nav, &mut BackgroundColor, &mut BorderColor),
        (With<OptionRow>, Without<Button>, Without<Chip>),
    >,
    mut buttons: Query<
        (&Nav, &Interaction, &mut BackgroundColor, &mut BorderColor),
        (With<Button>, Without<Chip>, Without<OptionRow>),
    >,
    mut chips: Query<
        (&Chip, &Interaction, &mut BackgroundColor, &mut BorderColor),
        (With<Chip>, Without<OptionRow>),
    >,
    mut chip_text: Query<(&ChipText, &mut TextColor)>,
) {
    let page = menu.page;
    let focus = focus.0;
    for (nav, mut bg, mut border) in &mut rows {
        let on = nav.page == page && nav.index == focus;
        let fill = if on { row_focus() } else { Color::NONE };
        if bg.0 != fill {
            bg.0 = fill;
        }
        let stroke = if on { edge() } else { Color::NONE };
        if border.left != stroke {
            border.set_all(stroke);
        }
    }
    for (nav, interaction, mut bg, mut border) in &mut buttons {
        let hot = *interaction != Interaction::None;
        let (fill, stroke) = if nav.page == Page::Play {
            (
                if hot {
                    Color::srgba(0.10, 0.13, 0.10, 0.82)
                } else {
                    Color::srgba(0.02, 0.035, 0.03, 0.66)
                },
                if hot {
                    edge()
                } else {
                    Color::srgba(0.88, 0.72, 0.43, 0.28)
                },
            )
        } else {
            let on = nav.page == page && nav.index == focus;
            (
                if on || hot { row_focus() } else { row_idle() },
                if on || hot { edge() } else { Color::NONE },
            )
        };
        if bg.0 != fill {
            bg.0 = fill;
        }
        if border.left != stroke {
            border.set_all(stroke);
        }
    }
    for (chip, interaction, mut bg, mut border) in &mut chips {
        let chosen = menu.values[chip.option] == chip.choice;
        let hot = *interaction != Interaction::None;
        let fill = if chosen {
            chip_on()
        } else if hot {
            chip_hover()
        } else {
            chip_idle()
        };
        if bg.0 != fill {
            bg.0 = fill;
        }
        let stroke = if chosen {
            accent()
        } else if hot {
            Color::srgba(1., 1., 1., 0.20)
        } else {
            Color::NONE
        };
        if border.left != stroke {
            border.set_all(stroke);
        }
    }
    for (label, mut color) in &mut chip_text {
        let chosen = menu.values[label.option] == label.choice;
        let ink_color = if chosen { ink() } else { muted() };
        if color.0 != ink_color {
            color.0 = ink_color;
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
        let count = OPTIONS[i].1.len();
        let step = if keys.just_pressed(KeyCode::ArrowLeft) {
            -1
        } else if keys.just_pressed(KeyCode::ArrowRight) {
            1
        } else {
            0
        };
        if step != 0 {
            menu.values[i] = (menu.values[i] as isize + step).rem_euclid(count as isize) as usize;
            if i == 8 {
                let level = menu.values[8];
                preset(&mut menu.values, level);
            } else if (1..5).contains(&i) || i == 10 {
                menu.values[8] = 3;
            }
            dirty = true;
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
        action = Some(Action::Option(0))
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
            Action::Option(i) => {
                menu.values[i] = (menu.values[i] + 1) % OPTIONS[i].1.len();
                if (1..5).contains(&i) || i == 10 {
                    menu.values[8] = 3;
                }
                dirty = true;
            }
            Action::Set(8, level) => {
                preset(&mut menu.values, level.min(3));
                dirty = true;
            }
            Action::Set(i, choice) => {
                if i < OPTIONS.len() && choice < OPTIONS[i].1.len() {
                    menu.values[i] = choice;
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
fn apply(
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
    shadow.size = if ultra { 4096 } else { 1024 };
    c.entity(cam.0)
        .insert(if v[2] == 1 { Msaa::Sample4 } else { Msaa::Off });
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
    mut menu: ResMut<Menu>,
    time: Res<Time>,
    mut phase: Local<Option<f32>>,
    mut wind_time: Local<f32>,
    mut foliage: ResMut<Assets<super::meadow::Grass>>,
    player: Single<&Transform, (With<Player>, Without<DirectionalLight>)>,
    mut views: Query<&mut DistanceFog>,
    mut sun: Single<(&mut DirectionalLight, &mut Transform)>,
    mut skies: ResMut<Assets<super::horizon::Sky>>,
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
    for (_, m) in foliage.iter_mut() {
        m.extension.weather = Vec4::new(dir_w.x, dir_w.y, speed, t);
    }
    let elevation = a.sin().abs();
    let dir = Vec3::new(a.cos(), 0.26 + elevation * 0.95, -0.73).normalize();
    sun.0.shadows_enabled = day > 0.12;
    sun.0.illuminance = 220. + day * (3600. + 3350. * elevation);
    sun.0.color = Color::srgb(
        0.49 + day * 0.51,
        0.68 + day * (0.09 + 0.21 * elevation),
        1. - day * 0.38 * (1. - elevation),
    );
    *sun.1 = Transform::from_translation(dir).looking_at(Vec3::ZERO, Vec3::Y);
    ambient.brightness = 215. + day * 1300.;
    for (_, sky) in skies.iter_mut() {
        sky.lighting = dir.extend(day);
    }
    for (_, w) in waters.iter_mut() {
        w.lighting = dir.extend(day);
    }
    for mut fog in &mut views {
        fog.color = Color::srgb(0.06 + day * 0.59, 0.10 + day * 0.63, 0.18 + day * 0.62);
        fog.directional_light_color = Color::NONE;
        fog.falloff = FogFalloff::Exponential {
            density: 0.015 + 0.037 * (1. - day),
        };
    }
}
