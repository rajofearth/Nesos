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
        app.add_systems(PostStartup, (setup, super::ferry::setup))
            .add_systems(
                Update,
                (update, score, beacon, super::ferry::sail)
                    .chain()
                    .after(super::control),
            );
    }
}

struct Site {
    p: Vec2,
    asset: &'static str,
    task: &'static str,
    action: &'static str,
}
const SITES: [Site; 6] = [
    Site {
        p: Vec2::new(-55., 39.),
        asset: "medical_box.glb#Scene0",
        task: "Three clicks. Dad's old signal. Who is using his call sign?\nCheck the first aid kit by the meadow.",
        action: "Read the note",
    },
    Site {
        p: Vec2::new(-33., -9.),
        asset: "metal_toolbox.glb#Scene0",
        task: "Mara's handwriting.   /   I saved you a seat on the last ferry.\nShe left the radio fuse in the toolbox by the river.",
        action: "Take the fuse",
    },
    Site {
        p: Vec2::new(-68., 330.),
        asset: "vintage_radio_transceiver.glb#Scene0",
        task: "A date scratched on the fuse. The day Dad died.\nRestore power to the shore radio.",
        action: "Fit the fuse",
    },
    Site {
        p: Vec2::new(-55., 39.),
        asset: "medical_box.glb#Scene0",
        task: "MARA   /   Three clicks meant come home. Remember?\nI left your ticket under the tray in the first aid kit.",
        action: "Lift the tray",
    },
    Site {
        p: Vec2::new(-68., 330.),
        asset: "",
        task: "Two tickets. Mara kept Dad's window seat for the urn.\nThe ferry needs our call. Return to the radio.",
        action: "Send call",
    },
    Site {
        p: Vec2::new(-78., 357.),
        asset: "",
        task: "MARA   /   I see your light. Meet me on the sand.\nFollow the gold marker to the waterline.",
        action: "Light the landing",
    },
];
#[derive(Resource)]
pub(super) struct Signal {
    pub(super) stage: usize,
    taps: usize,
    wrong: bool,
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
    SavedSettings::path().with_file_name("three-clicks-v1.txt")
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
fn setup(
    mut commands: Commands,
    state: Res<SceneState>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let ending = state.smoke && std::env::args().any(|a| a == "--ending");
    let ferry = state.smoke && std::env::args().any(|a| a == "--ferry");
    let preview = ferry || ending || state.smoke && std::env::args().any(|a| a == "--signal");
    let stage = if ending || ferry {
        6
    } else if preview {
        2
    } else if state.smoke {
        0
    } else {
        parse(&std::fs::read_to_string(save_path()).unwrap_or_default())
    };
    commands.insert_resource(Signal {
        stage,
        taps: 0,
        wrong: false,
        preview,
        failed: false,
    });
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.38, 0.05),
        emissive: LinearRgba::rgb(6., 1.6, 0.08),
        ..default()
    });
    let lens = meshes.add(Cylinder::new(0.041, 0.103));
    let foot = meshes.add(Cylinder::new(0.055, 0.034));
    let brass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.21, 0.11),
        metallic: 0.8,
        ..default()
    });
    for index in [0, 1, 2, 5] {
        let site = &SITES[index];
        let base = ground(site.p) + Vec3::new(-0.448, 0.782, 0.08);
        commands.spawn((
            Mesh3d(foot.clone()),
            MeshMaterial3d(brass.clone()),
            Transform::from_translation(base),
        ));
        commands.spawn((
            Beacon(index),
            Mesh3d(lens.clone()),
            MeshMaterial3d(glass.clone()),
            Transform::from_translation(base + Vec3::Y * 0.068),
            PointLight {
                color: Color::srgb(1., 0.47, 0.13),
                intensity: 0.,
                range: 2.2,
                shadows_enabled: false,
                ..default()
            },
        ));
        if index == 5 {
            commands.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.04, 0.88))),
                MeshMaterial3d(brass.clone()),
                Transform::from_translation(base - Vec3::Y * 0.44),
            ));
            continue;
        }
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
    let near_radio = signal.stage == 4 && !view.is_flying() && pos.distance(SITES[4].p) <= 3.;
    let short = keys.just_pressed(KeyCode::KeyE);
    let long = keys.just_pressed(KeyCode::KeyL);
    if !state.smoke && (short || (near_radio && long)) {
        if near_radio && !signal.failed {
            let (count, wrong) = pulse(signal.taps, long);
            signal.taps = count;
            signal.wrong = wrong;
            if count < 3 {
                return;
            }
            signal.taps = 0;
        }
        let next = if signal.failed {
            signal.stage
        } else if signal.stage == SITES.len()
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
            if next != signal.stage {
                signal.stage = next;
            }
        }
    }
    let mut label = if near_radio && !signal.failed {
        format!(
            "THE CROSSING    /    Call the ferry\nMARA   /   Short, long, short. Like Dad taught us.\n[E] Short    [L] Long     {} / 3    {}",
            signal.taps,
            if signal.wrong {
                "Static. Try again."
            } else {
                ""
            }
        )
    } else if let Some(site) = SITES.get(signal.stage) {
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
            "THREE CLICKS    {}/6    [J] Map    ·    {}\n{}",
            signal.stage + 1,
            hint,
            site.task
        )
    } else {
        "THE CROSSING    /    First light\nMara stands at the rail with two paper cups.\nFor the first time in a year, we take Dad home.\n\nTHE END     [E] at the meadow kit to replay".into()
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
        for stage in [1, 2, 3, 4, 0] {
            save_stage(&file, stage).unwrap();
            assert_eq!(parse(&std::fs::read_to_string(&file).unwrap()), stage);
        }
        std::fs::remove_file(file).unwrap();
    }
    #[test]
    fn ferry_call_requires_correct_sequence() {
        assert_eq!(pulse(0, true), (0, true));
        assert_eq!(pulse(1, false), (0, true));
        assert_eq!(
            [false, true, false]
                .into_iter()
                .fold(0, |n, b| pulse(n, b).0),
            3
        );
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
        assert_eq!(stage, 6);
        assert_eq!(parse("999"), 0);
    }
}

#[derive(Component)]
struct Cue(f32);
fn score(
    mut commands: Commands,
    signal: Res<Signal>,
    audio: Res<super::audio::SoundscapeState>,
    assets: Res<AssetServer>,
    mut active: Query<(Entity, &Cue, &mut AudioSink)>,
    mut previous: Local<Option<usize>>,
) {
    use bevy::audio::{AudioSinkPlayback, Volume};
    let master = audio.effective_master();
    let changed = previous.replace(signal.stage) != Some(signal.stage);
    for (entity, cue, mut sink) in &mut active {
        if changed {
            commands.entity(entity).despawn();
        } else {
            sink.set_volume(Volume::Linear(master * cue.0));
        }
    }
    if !changed || audio.smoke_muted {
        return;
    }
    let (file, gain) = match signal.stage {
        0 | 3 => ("squelch.ogg", 0.42),
        5 => ("squelch.ogg", 0.42),
        6 => ("homecoming.ogg", 0.58),
        _ => return,
    };
    commands.spawn((
        Cue(gain),
        AudioPlayer::new(assets.load(file)),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(master * gain)),
    ));
}

#[derive(Component)]
struct Beacon(usize);
fn beacon(
    time: Res<Time>,
    signal: Res<Signal>,
    mut lights: Query<(&Beacon, &mut PointLight, &mut Visibility)>,
) {
    let phase = time.elapsed_secs() % 4.;
    let flash = phase < 1.2 && phase % 0.4 < 0.19;
    for (id, mut light, mut visible) in &mut lights {
        let active = signal.target() == Some(SITES[id.0].p) || (signal.stage == 6 && id.0 == 5);
        *visible = if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        light.intensity = if active && flash { 1800. } else { 0. };
    }
}

fn pulse(n: usize, long: bool) -> (usize, bool) {
    if long == (n == 1) {
        (n + 1, false)
    } else {
        (0, true)
    }
}
