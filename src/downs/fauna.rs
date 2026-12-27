//! Rigged valley residents. Coordinates in the simulation are world-space XZ metres.
use super::*;
use std::time::Duration;

pub const WATER_Y: f32 = 0.0;
const DUCK_MAX_BOB: f32 = 0.012;

pub struct FaunaPlugin;

impl Plugin for FaunaPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn.after(setup)).add_systems(
            Update,
            (lighting, (simulate, animate).chain())
                .after(woods::update)
                .after(river_life::RiverLifeSet),
        );
    }
}

pub(super) fn view() -> Transform {
    let p = Vec2::new(-53.8, 27.6);
    let target = Vec2::new(-57.5, 28.);
    Transform::from_xyz(p.x, terrain_height(p) + 1.43, p.y).looking_at(
        Vec3::new(target.x, terrain_height(target) + 0.63, target.y),
        Vec3::Y,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Species {
    Deer,
    Fox,
    Rabbit,
    Duck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Behavior {
    Grazing,
    Walking,
    Drinking,
    Alert,
    Fleeing,
    Bedding,
    Listening,
    Patrolling,
    Foraging,
    Hopping,
    Paddling,
    Gliding,
}

use Behavior::*;
use Species::*;

#[derive(Component)]
struct Animal {
    species: Species,
    home: Vec2,
    pos: Vec2,
    facing: Vec2,
    goal: Vec2,
    state: Behavior,
    timer: f32,
    seed: f32,
    phase: f32,
}

#[derive(Resource)]
struct Rigs {
    clips: Vec<(Handle<AnimationGraph>, Vec<AnimationNodeIndex>)>,
    stone: Handle<Mesh>,
}

#[derive(Component)]
struct KeyLight;

fn spawn(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    camera: Single<Entity, With<DownsCamera>>,
) {
    let mut clips = Vec::new();
    for (file, count) in [("deer", 5), ("fox", 3), ("rabbit", 2), ("duck", 2)] {
        let path = format!("wildlife/{file}.glb");
        let (graph, nodes) = AnimationGraph::from_clips(
            (0..count).map(|i| assets.load(GltfAssetLabel::Animation(i).from_asset(path.clone()))),
        );
        clips.push((graphs.add(graph), nodes));
    }
    commands.insert_resource(Rigs {
        clips,
        stone: assets.load("rocks/boulder_01/stone.gltf#Mesh0/Primitive0"),
    });
    commands.spawn((
        KeyLight,
        DirectionalLight {
            shadows_enabled: false,
            ..default()
        },
    ));
    commands.entity(*camera).insert(DistanceFog::default());

    // The two northern meadows straddle the scenic path. Other groups live by
    // the west-bank alders and across the bend. Headings are measured from +X.
    let mut add = |species: Species, x: f32, z: f32, heading: f32, scale: f32| {
        let file = match species {
            Deer => "deer",
            Fox => "fox",
            Rabbit => "rabbit",
            Duck => "duck",
        };
        let p = Vec2::new(x, z);
        let animal = Animal::new(species, p, heading);
        commands.spawn((
            SceneRoot(
                assets.load(GltfAssetLabel::Scene(0).from_asset(format!("wildlife/{file}.glb"))),
            ),
            animal.transform(0.).with_scale(Vec3::splat(scale)),
            animal,
        ));
    };
    for (x, z, angle, scale) in [
        (-47.2, 25.9, 0.25, 1.08),
        (-41.3, 20.1, 2.65, 0.91),
        (-57.45, 29.35, -1.23, 1.0),
        (-65.7, 18.7, -0.6, 0.87),
        (-54.0, -31.0, 1.2, 1.04),
        (-58.1, -33.6, 2.4, 0.95),
    ] {
        add(Deer, x, z, angle, scale);
    }
    add(Fox, -57., 26.65, 1.1, 1.17);
    add(Fox, -68., 3., -0.9, 1.05);
    add(Fox, 28., -26., 0.4, 1.1);
    for (x, z) in [
        (-46.1, 28.3),
        (-49., 27.4),
        (-55.85, 27.95),
        (-62., 27.),
        (-39., 40.),
        (-49., 10.5),
        (-56., -37.),
    ] {
        add(Rabbit, x, z, 0.5 + hash21(Vec2::new(x, z)) * 2.5, 1.13);
    }
    for (z, lane) in [
        (-23., -0.29),
        (-26., -0.41),
        (-28., -0.33),
        (-44., 0.54),
        (-47., 0.69),
    ] {
        add(
            Duck,
            river_center(z) + lane * river_half_width(z),
            z,
            -1.9,
            1.32,
        );
    }
}

// Match the woodland shader's constant SH term, wrapped direct light and
// horizon haze. StandardMaterial applies exposure and a Lambert 1/pi factor.
fn lighting(
    state: Res<SceneState>,
    weather: Res<weather::WeatherState>,
    mut sun: Single<(&mut DirectionalLight, &mut Transform), With<KeyLight>>,
    mut ambient: ResMut<AmbientLight>,
    mut fog: Single<&mut DistanceFog, With<DownsCamera>>,
) {
    let tod = state.time_of_day();
    let day = tod.day * weather.day_factor();
    let cloud = weather.overcast;
    let dusk = (1. - smoothstep(0.09, 0.38, tod.light_dir.y)) * day;
    let rgb = |c: Vec3| Color::linear_rgb(c.x, c.y, c.z);
    let direct = Vec3::new(0.15, 0.22, 0.38).lerp(
        Vec3::new(1.74, 1.54, 1.20).lerp(Vec3::new(2.12, 0.96, 0.40), dusk),
        day,
    );
    let fill = Vec3::new(0.024, 0.038, 0.066).lerp(
        Vec3::new(0.209, 0.261, 0.367).lerp(Vec3::new(0.31, 0.312, 0.321), dusk),
        day,
    );
    let (light, pose) = &mut *sun;
    pose.look_to(-tod.light_dir, Vec3::Y);
    light.color = rgb(direct);
    light.illuminance = 2800. * (1. - 0.58 * cloud);
    ambient.color = rgb(fill);
    ambient.brightness = 2350. * (1. - 0.12 * cloud);
    fog.color = rgb(Vec3::new(0.010, 0.020, 0.046).lerp(
        Vec3::new(0.54, 0.61, 0.70).lerp(
            Vec3::new(0.84, 0.59, 0.42),
            dusk * 0.88 * (1. - 0.6 * cloud),
        ),
        day,
    ));
    fog.falloff = FogFalloff::Linear {
        start: 31.,
        end: 31. + 1. / (0.00138 + 0.00097 * (cloud * 0.75).max(1. - day)),
    };
}

#[derive(Default)]
struct Habitat {
    trees: Vec<(Vec2, f32)>,
    rocks: Vec<(Vec2, f32)>,
    cell: Option<IVec2>,
}

impl Habitat {
    fn clear(&self, p: Vec2, species: Species) -> bool {
        let radius = match species {
            Deer => 0.46,
            Fox => 0.29,
            Rabbit => 0.17,
            Duck => 0.48,
        };
        let dx = (p.x - river_center(p.y)).abs();
        let width = river_half_width(p.y);
        if species == Duck {
            if dx > width * 0.78 || terrain_height(p) > -0.22 {
                return false;
            }
        } else if dx < width * 0.86 || terrain_height(p) < 0.07 {
            return false;
        }
        self.rocks
            .iter()
            .chain(&self.trees)
            .all(|&(q, r)| p.distance_squared(q) >= (r + radius).powi(2))
    }

    // A newly streamed boulder can overlap a previously unloaded part of
    // the river. Resolve that overlap before steering, even for idle animals.
    fn resolve(&self, p: Vec2, species: Species) -> Vec2 {
        if self.clear(p, species) {
            return p;
        }
        for i in 1..=32 {
            for j in 0..16 {
                let q =
                    p + Vec2::from_angle(j as f32 * std::f32::consts::TAU / 16.) * (0.2 * i as f32);
                if self.clear(q, species) {
                    return q;
                }
            }
        }
        if species == Duck {
            // Guaranteed open-channel fallback so ducks never perch on boulders or banks
            for dz in [0., -2., 2., -4., 4., -7., 7.] {
                let z = p.y + dz;
                let rx = river_center(z);
                for frac in [0.0, -0.22, 0.22, -0.45, 0.45] {
                    let q = Vec2::new(rx + frac * river_half_width(z), z);
                    if self.clear(q, Duck) {
                        return q;
                    }
                }
            }
        }
        p
    }

    // Aim beside the trunk, in the same fern/bramble ring as understory.rs.
    fn cover(&self, species: Species, p: Vec2, away: Vec2) -> Vec2 {
        let range = if species == Rabbit { 14. } else { 28. };
        let mut best = p + away * range;
        let mut cost = f32::INFINITY;
        for &(tree, r) in &self.trees {
            let delta = tree - p;
            if delta.length_squared() > (range * 1.5).powi(2) || r < 0.14 {
                continue;
            }
            if away == Vec2::ZERO && delta.length() <= 11. * r && self.clear(p, species) {
                return p;
            }
            if away != Vec2::ZERO && delta.dot(away) < range * 0.25 {
                continue;
            }
            let side = delta.normalize_or_zero().perp();
            for sign in [-1., 1.] {
                let target = tree + side * sign * (r + if species == Deer { 1.65 } else { 0.88 });
                let score = delta.length() - 0.65 * delta.dot(away);
                if score < cost && self.clear(target, species) {
                    cost = score;
                    best = target;
                }
            }
        }
        best
    }

    fn bank(&self, p: Vec2) -> Option<Vec2> {
        let side = (p.x - river_center(p.y)).signum();
        for offset in [0., -3., 3., -6., 6., -10., 10.] {
            let z = p.y + offset;
            let width = river_half_width(z);
            for i in 0..20 {
                let q = Vec2::new(river_center(z) + side * (0.87 * width + 0.2 * i as f32), z);
                if self.clear(q, Deer) && terrain_height(q) < 0.33 {
                    return Some(q);
                }
            }
        }
        None
    }
}

struct Conditions {
    player: Vec2,
    rest: bool,
    drink: bool,
    time: f32,
}

impl Animal {
    fn new(species: Species, pos: Vec2, angle: f32) -> Self {
        let seed = hash21(pos + Vec2::new(0.13, 0.37));
        let mut a = Self {
            species,
            home: pos,
            pos,
            facing: Vec2::from_angle(angle),
            goal: pos,
            state: match species {
                Deer => Grazing,
                Fox => Listening,
                Rabbit => Foraging,
                Duck => Paddling,
            },
            timer: 7. + seed * 8.,
            seed,
            phase: seed * std::f32::consts::TAU,
        };
        if species == Duck {
            a.channel_goal(-1.);
        }
        a
    }

    fn channel_goal(&mut self, direction: f32) {
        let z = self.pos.y + 6. * direction;
        let lane = ((self.home.x - river_center(self.home.y)) / river_half_width(self.home.y))
            .clamp(-0.62, 0.62);
        self.goal = Vec2::new(
            river_center(z) + river_half_width(z) * lane + self.phase.sin(),
            z,
        );
    }

    fn decide(&mut self, env: &Habitat, c: &Conditions, dt: f32) {
        self.timer -= dt;
        let away = self.pos - c.player;
        let distance = away.length();
        let arrived = self.pos.distance_squared(self.goal) < 0.22 * 0.22;
        if self.species == Duck {
            if distance < 5.5 {
                self.state = Gliding;
                self.timer = 3.;
                let sign = if away.y >= 0. { 1. } else { -1. };
                self.channel_goal(sign);
                self.goal.x += away.x.clamp(-3., 3.);
                self.goal = env.resolve(self.goal, Duck);
            } else if self.timer <= 0. || arrived || !env.clear(self.goal, Duck) {
                self.state = Paddling;
                self.timer = 11.;
                self.channel_goal(if self.pos.y < self.home.y { 1. } else { -1. });
                self.goal = env.resolve(self.goal, Duck);
            }
            return;
        }
        let (alert, bolt) = match self.species {
            Deer => (13., 7.),
            Fox => (10., 5.),
            _ => (6., 3.2),
        };
        if self.state == Fleeing && !arrived && self.timer > 0. {
            return;
        }
        if distance < bolt || (self.state == Alert && distance < alert && self.timer <= 0.) {
            self.state = Fleeing;
            self.goal = env.cover(
                self.species,
                self.pos,
                away.try_normalize().unwrap_or(Vec2::X),
            );
            self.timer = 7.;
            return;
        }
        if distance < alert {
            if self.state != Alert {
                self.state = Alert;
                self.timer = 1.3 + self.seed;
            }
            self.facing = -away.normalize_or_zero();
            return;
        }
        if self.species == Deer && c.rest {
            if self.state != Bedding {
                self.state = Bedding;
                self.goal = env.cover(Deer, self.pos, Vec2::ZERO);
            }
            return;
        }
        if self.species == Deer && c.drink {
            if self.state != Drinking
                && let Some(bank) = env.bank(self.pos)
            {
                self.state = Drinking;
                self.goal = bank;
            }
            if self.state == Drinking {
                if arrived {
                    self.facing = Vec2::X * (river_center(self.pos.y) - self.pos.x).signum();
                }
                return;
            }
        }
        let moving = matches!(self.state, Walking | Patrolling | Hopping);
        if self.timer > 0.
            && !(moving && arrived)
            && !matches!(self.state, Alert | Fleeing | Bedding | Drinking)
        {
            return;
        }
        self.seed = (self.seed * 17.31 + 0.371).fract();
        if matches!(self.state, Grazing | Listening | Foraging) {
            let (state, range) = match self.species {
                Deer => (Walking, 6.),
                Fox => (Patrolling, 12.),
                _ => (Hopping, 2.4),
            };
            self.state = state;
            self.timer = 9. + 6. * self.seed;
            let angle = self.phase + c.time * 0.57;
            self.goal = self.home + Vec2::from_angle(angle) * range;
        } else {
            self.state = match self.species {
                Deer => Grazing,
                Fox => Listening,
                _ => Foraging,
            };
            self.timer = 2. + 6. * self.seed;
        }
    }

    fn speed(&self) -> f32 {
        if self.pos.distance_squared(self.goal) < 0.22 * 0.22 {
            return 0.;
        }
        match self.state {
            Walking | Drinking | Bedding => 1.15,
            Patrolling => 0.95,
            Hopping => 0.85,
            Fleeing => match self.species {
                Deer => 6.8,
                Fox => 4.5,
                _ => 3.6,
            },
            Paddling => 0.46,
            Gliding => 1.7,
            _ => 0.,
        }
    }

    fn step(&mut self, env: &Habitat, c: &Conditions, dt: f32) {
        self.decide(env, c, dt);
        let speed = self.speed();
        if speed == 0. {
            return;
        }
        let mut wanted = (self.goal - self.pos).normalize_or_zero();
        let swim = self.species == Duck;
        if swim {
            // Proactive smooth tangential steering around river boulders so ducks arc cleanly around rocks
            let mut avoid = Vec2::ZERO;
            for &(bp, rad) in &env.rocks {
                let d = self.pos - bp;
                let dist = d.length();
                let feel = rad + 1.45;
                if dist < feel && dist > 1e-4 {
                    let n = d / dist;
                    let tang = if self.phase.sin() >= 0.0 {
                        Vec2::new(-n.y, n.x)
                    } else {
                        Vec2::new(n.y, -n.x)
                    };
                    let w = (feel - dist) / feel;
                    avoid += (n * 0.85 + tang * 0.65) * (1.8 * w);
                }
            }
            if avoid.length_squared() > 1e-4 {
                wanted = (wanted + avoid).normalize_or_zero();
            }
        }
        let steer = if swim { 3.2 } else { 8. };
        let turn = self.facing.angle_to(wanted).clamp(-steer * dt, steer * dt);
        let heading = Vec2::from_angle(turn).rotate(self.facing);
        let stride = speed * dt * heading.dot(wanted).clamp(0.0, 1.);
        // Probe a body length ahead and slide around solids. Even a 50 ms
        // sprint step is shorter than the smallest inflated trunk diameter.
        let ahead: f32 = if swim { 0.65 } else { 0.35 };
        for angle in [0., 0.55, -0.55, 1.1, -1.1, 1.57, -1.57, 2.2, -2.2, 3.14] {
            let dir = Vec2::from_angle(angle).rotate(heading);
            let q = self.pos + dir * stride;
            if env.clear(q, self.species)
                && env.clear(
                    self.pos + dir * ahead.min(self.goal.distance(self.pos)),
                    self.species,
                )
            {
                self.facing = dir;
                self.pos = q;
                return;
            }
        }
        self.timer = 0.;
    }

    fn transform(&self, time: f32) -> Transform {
        let p = self.pos;
        let (y, up) = if self.species == Duck {
            let wave = time * 2.4 + self.phase;
            let bob = (0.011 * wave.sin()).clamp(-DUCK_MAX_BOB, DUCK_MAX_BOB);
            (
                WATER_Y + bob,
                Vec3::new(0.035 * wave.cos(), 1., 0.019 * wave.sin()).normalize(),
            )
        } else {
            let slope = |d| terrain_height(p - d) - terrain_height(p + d);
            let normal = Vec3::new(slope(Vec2::X * 0.35), 0.7, slope(Vec2::Y * 0.35)).normalize();
            (terrain_height(p), normal)
        };
        let dir = Vec3::new(self.facing.x, 0., self.facing.y);
        Transform::from_xyz(p.x, y, p.y).looking_to(dir.reject_from_normalized(up), up)
    }

    fn motion(&self) -> (usize, f32) {
        // tools/convert_wildlife.py fixes the GLB clip order at export.
        match (self.species, self.state) {
            (Deer, Grazing) => (3, 0.9),
            (Deer, Drinking) if self.speed() == 0. => (3, 0.7),
            (Deer, Bedding) if self.speed() == 0. => (4, 0.8),
            (Rabbit, Fleeing) => (1, 2.25),
            (_, Fleeing) => (2, 1.48),
            (Duck, Gliding) => (1, 1.65),
            (_, Alert) => (0, 0.22),
            _ if self.speed() > 0. => (1, 1.05),
            _ => (0, 0.86 + self.seed * 0.28),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn simulate(
    time: Res<Time>,
    state: Res<SceneState>,
    weather: Res<weather::WeatherState>,
    woods: Res<woods::Woods>,
    rigs: Res<Rigs>,
    camera: Single<&Transform, With<DownsCamera>>,
    meshes: Query<(&Mesh3d, &Transform), Without<Animal>>,
    river_stones: Query<(&river_life::RiverStone, &Transform), Without<Animal>>,
    mut animals: Query<(&mut Animal, &mut Transform), Without<DownsCamera>>,
    mut env: Local<Habitat>,
) {
    let dt = time.delta_secs().min(0.05);
    let eye = camera.translation.xz();
    let cell = (eye / 56.).round().as_ivec2();
    if env.cell != Some(cell) {
        env.cell = Some(cell);
        env.trees.clear();
        env.trees.extend(
            woods
                .planting()
                .filter(|(base, _, _)| base.xz().length_squared() < 160. * 160.)
                .map(|(base, size, breadth)| (base.xz(), 0.09 * size * breadth)),
        );
    }
    // Collect both woodland stones (`stone.gltf`) and procedural river boulders (`RiverStone`).
    env.rocks.clear();
    for (mesh, tr) in &meshes {
        if mesh.0 == rigs.stone {
            env.rocks
                .push((tr.translation.xz(), tr.scale.x.max(tr.scale.z) * 0.64));
        }
    }
    for (stone, tr) in &river_stones {
        env.rocks.push((tr.translation.xz(), stone.radius + 0.14));
    }
    let tod = state.time_of_day();
    let conditions = Conditions {
        // A stationary smoke camera is an observation point, not a player.
        player: if state.smoke && !state.traverse {
            Vec2::splat(1e4)
        } else {
            eye
        },
        rest: tod.day < 0.18 || weather.rain_intensity > 0.72,
        drink: tod.dawn_glow > 0.35 || (0.32..0.53).contains(&state.day_phase),
        time: time.elapsed_secs(),
    };
    for (mut animal, mut tr) in &mut animals {
        animal.pos = env.resolve(animal.pos, animal.species);
        animal.step(&env, &conditions, dt);
        let next = animal.transform(conditions.time);
        tr.translation = next.translation;
        tr.rotation = tr.rotation.slerp(next.rotation, 1. - (-12. * dt).exp());
    }
}

fn animate(
    mut commands: Commands,
    rigs: Res<Rigs>,
    animals: Query<&Animal>,
    parents: Query<&ChildOf>,
    mut players: Query<(
        Entity,
        &mut AnimationPlayer,
        Option<&mut AnimationTransitions>,
    )>,
) {
    for (entity, mut player, transitions) in &mut players {
        let Some(animal) = parents
            .iter_ancestors(entity)
            .find_map(|p| animals.get(p).ok())
        else {
            continue;
        };
        let (graph, nodes) = &rigs.clips[animal.species as usize];
        let (index, speed) = animal.motion();
        let clip = nodes[index];
        if let Some(mut transitions) = transitions {
            if transitions.get_main_animation() != Some(clip) {
                let blend = if index == 4 { 850 } else { 200 };
                transitions
                    .play(&mut player, clip, Duration::from_millis(blend))
                    .repeat();
            }
            if let Some(active) = player.animation_mut(clip) {
                active.set_speed(speed);
            }
        } else {
            let mut transitions = AnimationTransitions::new();
            transitions
                .play(&mut player, clip, Duration::ZERO)
                .repeat()
                .set_speed(speed)
                .seek_to(animal.seed * 0.8);
            commands
                .entity(entity)
                .insert((AnimationGraphHandle(graph.clone()), transitions));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEADOW: Vec2 = Vec2::new(-49., 24.);

    fn calm() -> Conditions {
        Conditions {
            player: Vec2::splat(800.),
            rest: false,
            drink: false,
            time: 0.,
        }
    }

    #[test]
    fn idle_animals_resume_foraging_after_an_unthreatened_walk() {
        let env = Habitat::default();
        for (kind, idle, travel) in [
            (Deer, Grazing, Walking),
            (Fox, Listening, Patrolling),
            (Rabbit, Foraging, Hopping),
        ] {
            let mut a = Animal::new(kind, MEADOW, 0.);
            a.timer = 0.;
            a.step(&env, &calm(), 0.05);
            assert_eq!(a.state, travel);
            assert_eq!(a.motion().0, 1);
            for _ in 0..310 {
                a.step(&env, &calm(), 0.05);
                if a.state == idle {
                    break;
                }
            }
            assert_eq!(a.state, idle);
            assert!(a.pos.distance(MEADOW) > 1.5);
            assert_eq!(a.speed(), 0.);
        }
    }

    #[test]
    fn newly_streamed_boulders_displace_residents_to_valid_ground_or_water() {
        for kind in [Deer, Fox, Rabbit, Duck] {
            let p = if kind == Duck {
                Vec2::new(river_center(7.), 7.)
            } else {
                MEADOW
            };
            let env = Habitat {
                rocks: vec![(p, 1.7)],
                ..default()
            };
            let q = env.resolve(p, kind);
            assert!(env.clear(q, kind));
            assert!(q.distance(p) < 2.4);
            assert_eq!(env.resolve(q, kind), q);
        }
    }

    #[test]
    fn grazing_stag_freezes_faces_the_player_and_bounds_for_cover() {
        let oak = MEADOW + Vec2::X * 12.;
        let env = Habitat {
            trees: vec![(oak, 0.28)],
            ..default()
        };
        let mut deer = Animal::new(Deer, MEADOW, 0.);
        assert_eq!(deer.motion().0, 3);
        let mut c = calm();
        c.player = MEADOW - Vec2::X * 11.;
        deer.step(&env, &c, 0.05);
        assert_eq!(deer.state, Alert);
        assert_eq!(deer.pos, MEADOW);
        assert!(deer.facing.dot(-Vec2::X) > 0.99);
        assert_eq!(deer.motion().0, 0);
        c.player.x += 6.;
        for _ in 0..29 {
            deer.step(&env, &c, 0.05);
            assert_eq!(deer.state, Fleeing);
            assert_eq!(deer.motion().0, 2);
            assert!(env.clear(deer.pos, Deer));
        }
        assert!(deer.goal.distance(oak) < 2.1);
        assert!(deer.pos.distance(c.player) > 10.);
    }

    #[test]
    fn shelter_under_canopy_until_disturbed_or_weather_clears() {
        let shade = MEADOW + Vec2::X * 5.;
        let env = Habitat {
            trees: vec![(shade, 0.28)],
            ..default()
        };
        let mut deer = Animal::new(Deer, MEADOW, 0.);
        let mut c = Conditions {
            rest: true,
            drink: true,
            ..calm()
        };
        deer.step(&env, &c, 0.05);
        assert_eq!(deer.state, Bedding);
        assert_eq!(deer.motion().0, 1);
        for _ in 0..140 {
            deer.step(&env, &c, 0.05);
        }
        assert!(deer.pos.distance(shade) < 2.2);
        assert_eq!(deer.motion().0, 4);
        assert_eq!(deer.speed(), 0.);
        c.player = deer.pos + Vec2::Y;
        deer.step(&env, &c, 0.05);
        assert_eq!(deer.state, Fleeing);
        for _ in 0..200 {
            deer.step(&env, &calm(), 0.05);
        }
        assert_ne!(deer.state, Bedding);
    }

    #[test]
    fn deer_walk_to_a_shallow_drinking_spot_on_their_own_bank() {
        let env = Habitat::default();
        for side in [-1., 1.] {
            let z = -12.;
            let p = Vec2::new(river_center(z) + side * (river_half_width(z) + 6.), z);
            let mut deer = Animal::new(Deer, p, 0.);
            let c = Conditions {
                drink: true,
                ..calm()
            };
            for _ in 0..240 {
                deer.step(&env, &c, 0.05);
                assert!(env.clear(deer.pos, Deer));
                assert!((deer.pos.x - river_center(deer.pos.y)) * side > 0.);
            }
            assert_eq!(deer.state, Drinking);
            assert_eq!(deer.motion().0, 3);
            assert!(terrain_height(deer.pos) < 0.46);
            assert_eq!(deer.facing.x, -side);
        }
    }

    #[test]
    fn fox_and_rabbit_freeze_then_seek_brush_past_trunk_and_rock() {
        for species in [Fox, Rabbit] {
            let cover = MEADOW + Vec2::X * 9.;
            let env = Habitat {
                trees: vec![(MEADOW + Vec2::X * 2., 0.3), (cover, 0.25)],
                rocks: vec![(MEADOW + Vec2::new(4., 0.6), 0.68)],
                ..default()
            };
            let mut a = Animal::new(species, MEADOW, 0.);
            let c = Conditions {
                player: MEADOW - Vec2::X * 5.5,
                ..calm()
            };
            a.step(&env, &c, 0.05);
            assert_eq!(a.state, Alert);
            assert_eq!(a.pos, MEADOW);
            for _ in 0..50 {
                a.step(&env, &c, 0.05);
            }
            assert_eq!(a.state, Fleeing);
            assert!(a.goal.distance(cover) < 1.2);
            for _ in 0..85 {
                a.step(&env, &c, 0.05);
                assert!(env.clear(a.pos, species));
            }
            assert!(
                a.pos.distance(cover) < 1.6,
                "{species:?} stopped at {:?}",
                a.pos
            );
        }
    }

    #[test]
    fn panicked_land_animals_cannot_run_into_the_channel() {
        let env = Habitat::default();
        for species in [Rabbit, Deer, Fox] {
            let p = Vec2::new(river_center(0.) - river_half_width(0.) - 3., 0.);
            let mut animal = Animal::new(species, p, 0.);
            let c = Conditions {
                player: p - Vec2::X,
                ..calm()
            };
            for _ in 0..150 {
                animal.step(&env, &c, 0.05);
                assert!(env.clear(animal.pos, species));
                assert!(animal.pos.x < river_center(animal.pos.y));
            }
        }
    }

    #[test]
    fn ducks_glide_from_waders_and_stay_on_the_water_around_rocks() {
        for z in [-84., -20., 30., 114.] {
            let p = Vec2::new(river_center(z) - 0.58 * river_half_width(z), z);
            let env = Habitat {
                rocks: vec![(p - Vec2::Y * 2., 0.84)],
                ..default()
            };
            let mut a = Animal::new(Duck, p, -1.7);
            let c = Conditions {
                player: p + Vec2::Y * 1.2,
                ..calm()
            };
            a.step(&env, &c, 0.05);
            assert_eq!(a.state, Gliding);
            let mut farthest: f32 = 0.;
            for i in 0..1200 {
                a.step(&env, &c, 0.05);
                assert!(env.clear(a.pos, Duck));
                assert!(terrain_height(a.pos) < -0.2);
                assert!(a.transform(i as f32 * 0.05).translation.y.abs() < 0.012);
                farthest = farthest.max(a.pos.distance(c.player));
            }
            assert!(farthest > 5.5, "duck stuck at {:?}", a.pos);
        }
    }

    #[test]
    fn ducks_stay_at_water_surface_and_clear_dense_boulders() {
        let z = -26.0;
        let rx = river_center(z);
        let rocks = vec![
            (Vec2::new(rx - 2.0, z), 1.25),
            (Vec2::new(rx + 1.8, z - 2.5), 1.4),
            (Vec2::new(rx - 0.8, z - 5.2), 1.15),
        ];
        let env = Habitat {
            rocks: rocks.clone(),
            ..default()
        };
        // Even if initialized directly on top of a boulder, resolve moves the duck to open water
        let mut duck = Animal::new(Duck, rocks[0].0, -1.6);
        duck.pos = env.resolve(duck.pos, Duck);
        assert!(env.clear(duck.pos, Duck));

        let c = calm();
        for step in 0..400 {
            duck.pos = env.resolve(duck.pos, Duck);
            duck.step(&env, &c, 0.05);
            let tr = duck.transform(step as f32 * 0.05);
            assert!(
                (tr.translation.y - WATER_Y).abs() <= DUCK_MAX_BOB + 1e-5,
                "duck floated/perched off water surface: y={}",
                tr.translation.y
            );
            assert!(
                terrain_height(duck.pos) < -0.20,
                "duck entered shallow/dry ground: bed={}",
                terrain_height(duck.pos)
            );
            for &(bp, rad) in &rocks {
                assert!(
                    duck.pos.distance(bp) >= rad + 0.47,
                    "duck clipped boulder at {bp:?}: dist={}, rad={rad}",
                    duck.pos.distance(bp)
                );
            }
        }
    }

    #[test]
    fn stance_tracks_surface_and_preserves_forward_direction() {
        for kind in [Fox, Rabbit, Deer] {
            let animal = Animal::new(kind, MEADOW, 0.7);
            let t = animal.transform(0.);
            assert_eq!(t.translation.y, terrain_height(MEADOW));
            assert!(t.forward().xz().normalize().dot(animal.facing) > 0.97);
            let tangent = Vec3::new(
                0.7,
                terrain_height(MEADOW + Vec2::X * 0.35) - terrain_height(MEADOW - Vec2::X * 0.35),
                0.,
            );
            assert!(t.up().dot(tangent).abs() < 0.0001);
        }
    }
}
