//! Poly Haven ship_pinnace, a traditional sailing ferry on the south coast.
use super::rescue::Signal;
use bevy::prelude::*;
#[derive(Component)]
pub struct Launch;
pub fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        Launch,
        SceneRoot(assets.load("pinnace/vessel.gltf#Scene0")),
        Transform::from_scale(Vec3::splat(0.68)),
        Visibility::Hidden,
    ));
}
pub fn sail(
    signal: Res<Signal>,
    time: Res<Time>,
    mut vessel: Single<(&mut Transform, &mut Visibility), With<Launch>>,
) {
    let t = time.elapsed_secs();
    let (pose, vis) = &mut *vessel;
    **vis = if signal.stage >= 4 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let target = if signal.stage >= 6 { 388. } else { 434. };
    let z = if pose.translation.z == 0. {
        target
    } else {
        pose.translation.z
            + (target - pose.translation.z) * (1. - (-time.delta_secs() * 0.125).exp())
    };
    pose.translation = Vec3::new(
        62. + 3. * (t * 0.07).sin(),
        -0.18 + 0.12 * (t * 1.3).sin(),
        z,
    );
    pose.rotation = Quat::from_euler(
        EulerRot::YXZ,
        1.16,
        0.029 * (t * 1.12).sin(),
        0.016 * (t * 0.83).sin(),
    );
}
