//! Last Signal. Three physical stations, with progress saved after each interaction.
use super::{
    DownsCamera, SceneState,
    menu::{HudMode, MenuState, SavedSettings},
    player::View,
    terrain_height,
};
use bevy::prelude::*;

pub struct RescuePlugin;
impl Plugin for RescuePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, setup)
            .add_systems(Update, update.after(super::control));
    }
}

struct Site {
    p: Vec2,
    asset: &'static str,
    task: &'static str,
    action: &'static str,
}
const SITES: [Site; 3] = [
    Site {
        p: Vec2::new(-55., 39.),
        asset: "medical_box.glb#Scene0",
        task: "Search the first aid kit for the crew's note",
        action: "Read the note",
    },
    Site {
        p: Vec2::new(-33., -9.),
        asset: "metal_toolbox.glb#Scene0",
        task: "The radio is dead. Find a fuse by the river",
        action: "Take the fuse",
    },
    Site {
        p: Vec2::new(-68., 330.),
        asset: "vintage_radio_transceiver.glb#Scene0",
        task: "Repair the radio on the south shore",
        action: "Fit fuse and call for rescue",
    },
];
#[derive(Resource)]
pub(super) struct Signal {
    stage: usize,
    preview: bool,
    failed: bool,
}
impl Signal {
    pub(super) fn target(&self) -> Option<Vec2> {
        SITES.get(self.stage).map(|s| s.p)
    }
}
#[derive(Component)]
struct Objective;

fn save_path() -> std::path::PathBuf {
    SavedSettings::path().with_file_name("last-signal-v1.txt")
}
fn save_stage(path: &std::path::Path, stage: usize) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, stage.to_string())?;
    std::fs::rename(tmp, path)
}
fn parse(s: &str) -> usize {
    s.trim()
        .parse()
        .ok()
        .filter(|n: &usize| *n <= SITES.len())
        .unwrap_or(0)
}
fn ground(p: Vec2) -> Vec3 {
    Vec3::new(p.x, terrain_height(p), p.y)
}
pub fn preview() -> Transform {
    let at = ground(SITES[2].p);
    Transform::from_translation(at + Vec3::new(0.95, 1.62, 2.12))
        .looking_at(at + Vec3::Y * 0.79, Vec3::Y)
}
fn setup(mut commands: Commands, state: Res<SceneState>, assets: Res<AssetServer>) {
    let preview = state.smoke && std::env::args().any(|a| a == "--signal");
    let stage = if preview {
        2
    } else if state.smoke {
        0
    } else {
        parse(&std::fs::read_to_string(save_path()).unwrap_or_default())
    };
    commands.insert_resource(Signal {
        stage,
        preview,
        failed: false,
    });
    for site in &SITES {
        let at = ground(site.p) - Vec3::Y * 0.07;
        for y in [0., 0.416] {
            commands.spawn((
                SceneRoot(assets.load("wooden_military_crate.glb#Scene0")),
                Transform::from_translation(at + Vec3::Y * y),
            ));
        }
        commands.spawn((
            SceneRoot(assets.load(site.asset)),
            Transform::from_translation(at + Vec3::Y * 0.835),
        ));
    }
    commands.spawn((
        Objective,
        Text::new(""),
        TextFont {
            font_size: 16.,
            ..default()
        },
        TextColor(Color::srgb(0.99, 0.96, 0.85)),
        BackgroundColor(Color::srgba(0.025, 0.043, 0.047, 0.78)),
        BorderRadius::all(px(5)),
        Node {
            position_type: PositionType::Absolute,
            left: px(18),
            top: px(18),
            padding: UiRect::axes(px(15), px(11)),
            ..default()
        },
    ));
}
fn advance(stage: usize, position: Vec2, flying: bool) -> usize {
    if !flying
        && SITES
            .get(stage)
            .is_some_and(|site| site.p.distance(position) <= 3.0)
    {
        stage + 1
    } else {
        stage
    }
}
fn update(
    mut signal: ResMut<Signal>,
    state: Res<SceneState>,
    menu: Res<MenuState>,
    keys: Res<ButtonInput<KeyCode>>,
    view: Res<View>,
    tour: Res<super::quality::ScenicTour>,
    cam: Single<&Transform, With<DownsCamera>>,
    mut hud: Single<(&mut Text, &mut Visibility), With<Objective>>,
) {
    let hidden = menu.is_open()
        || tour.active
        || (!signal.preview && (state.smoke || menu.hud_mode() == HudMode::Off));
    *hud.1 = if hidden {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    if menu.is_open() || tour.active || (state.smoke && !signal.preview) {
        return;
    }
    let pos = view.contact(cam.translation.xz()).xy();
    if !state.smoke && keys.just_pressed(KeyCode::KeyE) {
        let next = if signal.stage == SITES.len()
            && !signal.failed
            && !view.is_flying()
            && pos.distance(SITES[0].p) <= 3.
        {
            0
        } else {
            advance(signal.stage, pos, view.is_flying())
        };
        if next != signal.stage || signal.failed {
            let path = save_path();
            signal.failed = save_stage(&path, next).is_err();
            signal.stage = next;
        }
    }
    let mut label = if let Some(site) = SITES.get(signal.stage) {
        let d = site.p - pos;
        let f = cam.forward().xz().normalize_or_zero();
        let bearing = d.dot(cam.right().xz()).atan2(d.dot(f)).to_degrees();
        let direction = if bearing.abs() > 135. {
            "Behind"
        } else if bearing > 16. {
            "Right"
        } else if bearing < -16. {
            "Left"
        } else {
            "Ahead"
        };
        let hint = if d.length() <= 3. && !view.is_flying() {
            format!("[E]  {}", site.action)
        } else {
            format!("{}   {:.0} m", direction, d.length())
        };
        format!(
            "LAST SIGNAL    {}/3    [J] Map    ·    {}\n{}",
            signal.stage + 1,
            hint,
            site.task
        )
    } else {
        "LAST SIGNAL    ·    Transmission received\nThe coast guard has your position. [E] at the kit to replay.".into()
    };
    if signal.failed {
        label.push_str("\nSave failed. Press E to retry.");
    }
    if hud.0.0 != label {
        hud.0.0 = label;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checkpoints_replace_previous_stage_on_disk() {
        let file =
            std::env::temp_dir().join(format!("nesos-signal-test-{}.txt", std::process::id()));
        for stage in [1, 2, 3, 0] {
            save_stage(&file, stage).unwrap();
            assert_eq!(parse(&std::fs::read_to_string(&file).unwrap()), stage);
        }
        std::fs::remove_file(file).unwrap();
    }
    #[test]
    fn run_requires_each_stop_on_foot() {
        let mut stage = 0;
        for site in &SITES {
            assert!(terrain_height(site.p) > 0.0, "submerged site {:?}", site.p);
            assert_eq!(advance(stage, site.p, true), stage);
            assert_eq!(advance(stage, site.p + Vec2::X * 4., false), stage);
            stage = advance(stage, site.p, false);
            assert_eq!(parse(&stage.to_string()), stage);
        }
        assert_eq!(stage, 3);
        assert_eq!(parse("999"), 0);
    }
}
