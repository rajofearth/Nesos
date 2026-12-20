use super::{Player, Session};
use bevy::{
    light::VolumetricFog,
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
}
#[derive(Resource)]
pub struct Menu {
    page: Page,
    values: [usize; 8],
    smoke: bool,
}
const OPTIONS: [(&str, &[&str]); 8] = [
    ("Window size", &["1280 x 800", "1920 x 1200"]),
    ("Shadows", &["Off", "Standard", "Soft"]),
    ("Light shafts", &["Off", "Low", "High"]),
    ("Bloom", &["Off", "On"]),
    ("Colour", &["Natural", "Cinema"]),
    ("Look speed", &["Slow", "Normal", "Fast"]),
    ("River audio", &["Muted", "25%", "50%", "75%", "100%"]),
    ("HUD", &["Off", "FPS", "Full"]),
];
const DEFAULT: [usize; 8] = [0, 1, 2, 1, 1, 1, 4, 1];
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
}
#[derive(Component, Clone, Copy, PartialEq)]
enum Action {
    Open,
    Resume,
    Settings,
    Back,
    Quit,
    Option(usize),
    Defaults,
}
#[derive(Component)]
struct Value(usize);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, (input, apply).chain().before(super::walk));
}
fn setup(mut c: Commands, session: Res<Session>, mut fonts: ResMut<Assets<Font>>) {
    let mut values = DEFAULT;
    if !session.smoke {
        if let Ok(s) = std::fs::read_to_string("settings-v1.txt") {
            for (i, v) in s.split_whitespace().take(8).enumerate() {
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
    let cream = Color::srgb(0.93, 0.94, 0.88);
    let gold = Color::srgb(0.71, 0.84, 1.0);
    let font = |n| TextFont {
        font: face.clone(),
        font_size: n,
        ..default()
    };
    for page in [Page::Play, Page::Pause, Page::Settings] {
        let play = page == Page::Play;
        let mut root = Node {
            position_type: PositionType::Absolute,
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            ..default()
        };
        if play {
            root.left = px(18);
            root.top = px(16);
        } else {
            root.width = percent(100);
            root.height = percent(100);
            root.justify_content = JustifyContent::Center;
            root.align_items = AlignItems::Center;
        }
        let bg = if play {
            Color::NONE
        } else {
            Color::srgba(0., 0., 0., 0.46)
        };
        c.spawn((page, root, GlobalZIndex(50), BackgroundColor(bg)))
            .with_children(|root| {
                root.spawn((
                    Node {
                        width: px(if play {
                            110.
                        } else if page == Page::Pause {
                            300.
                        } else {
                            420.
                        }),
                        padding: UiRect::all(px(if play { 0. } else { 24. })),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(5),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.075, 0.083, 0.095, 0.97)),
                ))
                .with_children(|p| {
                    if !play {
                        p.spawn((
                            Text::new(if page == Page::Pause {
                                "Paused"
                            } else {
                                "Settings"
                            }),
                            font(27.),
                            TextColor(cream),
                            Node {
                                align_self: AlignSelf::Center,
                                margin: UiRect::bottom(px(12)),
                                ..default()
                            },
                        ));
                    }
                    let mut button = |a: Action, label: &str| {
                        p.spawn((
                            Button,
                            a,
                            Node {
                                width: percent(100),
                                height: px(if play { 32. } else { 40. }),
                                align_items: AlignItems::Center,
                                justify_content: if matches!(a, Action::Option(_)) {
                                    JustifyContent::SpaceBetween
                                } else {
                                    JustifyContent::Center
                                },
                                padding: UiRect::horizontal(px(14)),
                                ..default()
                            },
                            BackgroundColor(idle()),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                Text::new(label),
                                font(if play { 13. } else { 16. }),
                                TextColor(cream),
                            ));
                            if let Action::Option(i) = a {
                                b.spawn((Text::new(""), font(16.), TextColor(gold), Value(i)));
                            }
                        });
                    };
                    match page {
                        Page::Play => button(Action::Open, "Pause"),
                        Page::Pause => {
                            button(Action::Resume, "Resume");
                            button(Action::Settings, "Settings");
                            button(Action::Quit, "Quit to desktop");
                        }
                        Page::Settings => {
                            for (i, (label, _)) in OPTIONS.iter().enumerate() {
                                button(Action::Option(i), label);
                            }
                            button(Action::Defaults, "Restore defaults");
                            button(Action::Back, "Back");
                        }
                    }
                });
            });
    }
}
fn idle() -> Color {
    Color::srgb(0.14, 0.15, 0.17)
}
fn input(
    mut menu: ResMut<Menu>,
    keys: Res<ButtonInput<KeyCode>>,
    mut buttons: Query<(&Interaction, &Action, &mut BackgroundColor), Changed<Interaction>>,
    mut exit: MessageWriter<AppExit>,
    session: Res<Session>,
    mut last: Local<u32>,
) {
    let mut action = None;
    for (i, a, mut bg) in &mut buttons {
        bg.0 = if *i == Interaction::None {
            idle()
        } else {
            Color::srgb(0.22, 0.29, 0.37)
        };
        if *i == Interaction::Pressed {
            action = Some(*a);
        }
    }
    if keys.just_pressed(KeyCode::Escape) {
        action = Some(match menu.page {
            Page::Play => Action::Open,
            Page::Pause => Action::Resume,
            Page::Settings => Action::Back,
        });
    }
    if keys.just_pressed(KeyCode::F1) {
        action = Some(Action::Option(7))
    }
    if keys.just_pressed(KeyCode::F4) {
        action = Some(Action::Option(0))
    }
    if session.smoke && session.samples != *last && std::env::args().any(|a| a == "--menu") {
        *last = session.samples;
        action = match *last {
            5 => Some(Action::Open),
            7 => Some(Action::Settings),
            9 => Some(Action::Option(2)),
            11 => Some(Action::Option(2)),
            17 => Some(Action::Back),
            19 => Some(Action::Resume),
            _ => None,
        };
    }
    let Some(action) = action else { return };
    match action {
        Action::Open | Action::Back => menu.page = Page::Pause,
        Action::Settings => menu.page = Page::Settings,
        Action::Resume => menu.page = Page::Play,
        Action::Quit => {
            exit.write(AppExit::Success);
        }
        Action::Option(i) => menu.values[i] = (menu.values[i] + 1) % OPTIONS[i].1.len(),
        Action::Defaults => menu.values = DEFAULT,
    }
    if !menu.smoke && matches!(action, Action::Option(_) | Action::Defaults) {
        let data = menu.values.map(|v| v.to_string()).join(" ");
        if let Err(e) = std::fs::write("settings-v1.txt", data) {
            warn!("Settings save failed {e}");
        }
    }
}
fn apply(
    menu: Res<Menu>,
    mut pages: Query<(&Page, &mut Node)>,
    mut labels: Query<(&Value, &mut Text)>,
    mut win: Single<(&mut Window, &mut CursorOptions)>,
    mut clock: ResMut<Time<Virtual>>,
    mut hud: Single<(&mut Visibility, &mut Hud)>,
    mut sun: Single<&mut DirectionalLight>,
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
    for (i, mut t) in &mut labels {
        t.0 = format!("{}  >", OPTIONS[i.0].1[v[i.0]]);
    }
    if !menu.is_changed() {
        return;
    }
    let (w, h) = if v[0] == 0 { (1280, 800) } else { (1920, 1200) };
    if win.0.physical_width() != w {
        win.0.resolution.set_physical_resolution(w, h);
    }
    hud.1.0 = v[7] == 2;
    *hud.0 = if v[7] != 0 && !menu.stopped() {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    sun.shadows_enabled = v[1] != 0;
    use bevy::light::ShadowFilteringMethod;
    c.entity(cam.0).insert(if v[1] == 2 {
        ShadowFilteringMethod::Gaussian
    } else {
        ShadowFilteringMethod::Hardware2x2
    });
    if v[2] == 0 {
        c.entity(cam.0).remove::<VolumetricFog>();
    } else {
        c.entity(cam.0).insert(VolumetricFog {
            step_count: if v[2] == 1 { 5 } else { 9 },
            ambient_intensity: 0.16,
            ..default()
        });
    }
    cam.2.intensity = if v[3] == 1 { 0.065 } else { 0. };
    *cam.1 = if v[4] == 1 {
        super::stream::grade()
    } else {
        default()
    };
}
