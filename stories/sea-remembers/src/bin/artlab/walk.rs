use bevy::prelude::{Quat, Vec3};
use std::f32::consts::TAU;
const PERIOD: f32 = 1.18;
const HALF_STRIDE: f32 = 0.214;
const STANCE: f32 = 0.62;

fn target(phase: f32) -> (f32, f32) {
    let p = phase.rem_euclid(1.);
    if p < STANCE {
        return (HALF_STRIDE * (1. - 2. * p / STANCE), 0.);
    }
    let s = (p - STANCE) / (1. - STANCE);
    // Cubic Hermite return with the same belt velocity at both contacts.
    let v = -(1. - STANCE) / STANCE;
    let f = s * s * (3. - 2. * s) + v * s * (1. - s) * (1. - 2. * s);
    (
        HALF_STRIDE * (2. * f - 1.),
        0.072 * (s * TAU * 0.5).sin().powi(2),
    )
}

fn shift(phase: f32) -> Vec3 {
    let a = TAU * (phase - 0.055);
    Vec3::new(0.022 * a.sin(), -0.032 - 0.012 * (2. * a).cos(), 0.)
}

// Bind-space differences and global rotations measured on the exported rig.
// The two legs have different local X axes. Solve in model coordinates and
// conjugate each relative rotation into its own joint frame.
fn chain(left: bool, phase: f32) -> [(Quat, Vec3); 3] {
    let side = if left { 1. } else { -1. };
    let upper = Vec3::new(0.020242 * side, -0.432939, -0.008939);
    let lower = Vec3::new(0.017701 * side, -0.401014, -0.015453);
    let (travel, lift) = target(phase + if left { 0. } else { 0.5 });
    let ankle = Vec3::new(-0.009 * side, -0.826, travel) - shift(phase) + Vec3::Y * lift;
    let axis = ankle.normalize();
    let pole = Vec3::new(side * 0.09, 0., 1.)
        .reject_from_normalized(axis)
        .normalize();
    let d = ankle.length().min(upper.length() + lower.length() - 0.0001);
    let projection = (d * d + upper.length_squared() - lower.length_squared()) / (2. * d);
    let knee = axis * projection
        + pole
            * (upper.length_squared() - projection * projection)
                .max(0.)
                .sqrt();
    let thigh = Quat::from_rotation_arc(upper.normalize(), knee.normalize());
    let shin = Quat::from_rotation_arc(lower.normalize(), (ankle - knee).normalize());
    let foot = Quat::from_rotation_x(lift * 1.85);
    let frames = if left {
        [
            [-0.4453453, -0.4779861, 0.5430401, 0.5275456],
            [-0.4410175, -0.4819821, 0.5382615, 0.5324203],
            [-0.4541428, -0.4687206, 0.5272345, 0.5441315],
        ]
    } else {
        [
            [-0.5275455, 0.54304, 0.4779862, -0.4453453],
            [-0.5324203, 0.5382615, 0.4819822, -0.4410175],
            [-0.5441315, 0.5272344, 0.4687207, -0.4541428],
        ]
    };
    let turns = [thigh, thigh.inverse() * shin, shin.inverse() * foot];
    std::array::from_fn(|i| {
        let frame = Quat::from_array(frames[i]).normalize();
        (
            frame.inverse() * turns[i] * frame,
            [upper, lower, Vec3::ZERO][i],
        )
    })
}

pub(super) fn offset(bone: &str, seconds: f32) -> (Quat, Vec3) {
    let phase = seconds / PERIOD;
    let wave = (TAU * (phase - 0.055)).cos();
    let left = bone.starts_with("Left");
    let turn = match bone {
        "Hips" => return (Quat::IDENTITY, shift(phase)),
        "LeftUpLeg" | "RightUpLeg" => chain(left, phase)[0].0,
        "LeftLeg" | "RightLeg" => chain(left, phase)[1].0,
        "LeftFoot" | "RightFoot" => chain(left, phase)[2].0,
        "LeftArm" | "RightArm" => Quat::from_rotation_z(0.245 * wave),
        "LeftForeArm" | "RightForeArm" => Quat::from_rotation_z(0.055 * wave),
        "Spine1" => Quat::from_rotation_x(0.047 * wave),
        _ => Quat::IDENTITY,
    };
    (turn, Vec3::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contact_is_stationary_in_the_travel_frame() {
        for left in [false, true] {
            for i in 0..=100 {
                let u = STANCE * i as f32 / 100.;
                let p = if left { u } else { u - 0.5 };
                let [(a, v), (b, w), _] = chain(left, p);
                let frames = if left {
                    [
                        [-0.4453453, -0.4779861, 0.5430401, 0.5275456],
                        [-0.4410175, -0.4819821, 0.5382615, 0.5324203],
                    ]
                } else {
                    [
                        [-0.5275455, 0.54304, 0.4779862, -0.4453453],
                        [-0.5324203, 0.5382615, 0.4819822, -0.4410175],
                    ]
                };
                let [f, g] = frames.map(|q| Quat::from_array(q).normalize());
                let pos = shift(p) + (f * a * f.inverse()) * (v + (g * b * g.inverse()) * w);
                let expected = Vec3::new(
                    if left { -0.009 } else { 0.009 },
                    -0.826,
                    HALF_STRIDE - 2. * HALF_STRIDE * u / STANCE,
                );
                assert!(
                    pos.distance(expected) < 0.0001,
                    "{u}: {pos} expected {expected}"
                );
            }
        }
    }
}
