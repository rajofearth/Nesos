use crate::world::noise;
use bevy::{
    asset::RenderAssetUsages, light::NotShadowCaster, mesh::Indices, prelude::*,
    render::render_resource::PrimitiveTopology,
};
fn ridge(x: f32, z: f32) -> f32 {
    let d = x.abs().max(z.abs());
    let hills = 0.28 + 0.24 * noise(x * 0.017, z * 0.017) + 0.09 * noise(x * 0.079, z * 0.079);
    let mountain =
        0.23 + 0.36 * (1. - noise(x * 0.008, z * 0.008).abs()) + 0.11 * noise(x * 0.041, z * 0.041);
    -3. + (d - 26.).max(0.).min(78.) * hills + (d - 78.).max(0.) * mountain
}
pub fn spawn(c: &mut Commands, m: &mut Assets<Mesh>, a: &mut Assets<StandardMaterial>) {
    let mut sky = Sphere::new(650.).mesh().uv(96, 48);
    let colors: Vec<_> = sky
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap()
        .iter()
        .map(|p| {
            let d = Vec3::from_array(*p).normalize();
            let glow = d.dot(Vec3::new(18., 32., -75.).normalize()).max(0.);
            let base =
                Vec3::new(0.68, 0.78, 0.86).lerp(Vec3::new(0.11, 0.24, 0.39), d.y.max(0.).sqrt());
            (base + Vec3::new(1., 0.76, 0.46) * (glow.powi(14) * 0.64 + glow.powi(720) * 4.))
                .extend(1.)
                .to_array()
        })
        .collect();
    sky.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    let material = a.add(StandardMaterial {
        unlit: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    c.spawn((
        Name::new("Sky"),
        Mesh3d(m.add(sky)),
        MeshMaterial3d(material.clone()),
        NotShadowCaster,
    ));
    let mut positions = vec![];
    let mut colors = vec![];
    let mut indices = vec![];
    for j in 0..=240u32 {
        for i in 0..=240u32 {
            let x = i as f32 * 2. - 240.;
            let z = j as f32 * 2. - 240.;
            let h = ridge(x, z);
            let slope = (ridge(x + 1., z) - h).clamp(-1., 1.);
            let snow = ((h - 54. + noise(x * 0.12, z * 0.12) * 9.) / 16.).clamp(0., 1.);
            let base = Vec3::new(0.095, 0.142, 0.137).lerp(Vec3::new(0.75, 0.8, 0.83), snow)
                * (0.85 + slope * 0.35);
            let haze = 1. - (-x.hypot(z) * 0.006).exp();
            colors.push(
                base.lerp(Vec3::new(0.56, 0.65, 0.73), haze)
                    .extend(1.)
                    .to_array(),
            );
            positions.push([x, h, z]);
            if j < 240 && i < 240 && x.abs().max(z.abs()) >= 26. {
                let k = j * 241 + i;
                indices.extend([k, k + 241, k + 1, k + 1, k + 241, k + 242]);
            }
        }
    }
    let mut seed = 732917u32;
    let mut r = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as f32 / 4294967296.
    };
    let mut count = 0;
    for _ in 0..3200 {
        let x = r() * 188. - 94.;
        let z = r() * 188. - 94.;
        if x.abs().max(z.abs()) < 29. {
            continue;
        }
        let y = ridge(x, z) - 1.4;
        let h = 6. + r() * 14.;
        let tint = Vec3::new(0.045, 0.085, 0.064).lerp(
            Vec3::new(0.48, 0.57, 0.62),
            1. - (-x.hypot(z) * 0.009).exp(),
        );
        count += 1;
        for tier in 0..4 {
            let f = tier as f32 * 0.18;
            let k = positions.len() as u32;
            positions.push([x, y + h * (f + 0.47), z]);
            colors.push((tint * 1.1).extend(1.).to_array());
            for i in 0..6 {
                let t = i as f32 * std::f32::consts::TAU / 6. + f;
                let radius = h * (0.09 + r() * 0.054) * (1. - f);
                positions.push([
                    x + radius * t.cos(),
                    y + h * (f + 0.1 * r()),
                    z + radius * t.sin(),
                ]);
                colors.push((tint * (0.71 + r() * 0.25)).extend(1.).to_array());
                indices.extend([k, k + 1 + i, k + 1 + (i + 1) % 6]);
            }
        }
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0.0f32, 1., 0.]; positions.len()],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices));
    c.spawn((
        Name::new(format!("Ridges and {count} distant pines")),
        Mesh3d(m.add(mesh)),
        MeshMaterial3d(material),
        NotShadowCaster,
    ));
}
