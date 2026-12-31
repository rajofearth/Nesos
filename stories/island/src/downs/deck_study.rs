//! Opt-in shot study. Everything is positioned relative to one fixed deck datum.
use super::*;
use std::f32::consts::TAU;
const ORIGIN: Vec3 = Vec3::new(-35., 1.45, 414.);
pub fn enabled() -> bool {
    std::env::args().any(|a| a == "--smoke") && std::env::args().any(|a| a == "--deck-study")
}
pub fn camera() -> Transform {
    Transform::from_translation(ORIGIN + Vec3::new(0.05, 1.28, 0.48))
        .looking_at(ORIGIN + Vec3::new(-1.54, 1.08, -3.), Vec3::Y)
}
// Sweep a continuous tube along a hand-drawn centreline. Parallel transport keeps
// the twist continuous through the turns of the three-strand mooring line.
fn tube(path: &[Vec3], radius: f32, rope: bool) -> Mesh {
    let mut pos = vec![];
    let mut norm = vec![];
    let mut uv = vec![];
    let mut idx = vec![];
    let mut u = Vec3::Z;
    let mut length = 0.;
    let sides = if rope { 36 } else { 24 };
    for (i, &p) in path.iter().enumerate() {
        let tangent = (path[(i + 1).min(path.len() - 1)] - path[i.saturating_sub(1)]).normalize();
        if i == 0 && tangent.dot(u).abs() > 0.9 {
            u = Vec3::Y;
        }
        if i > 0 {
            length += p.distance(path[i - 1]);
        }
        let v = tangent.cross(u).normalize();
        u = v.cross(tangent);
        for j in 0..=sides {
            let angle = TAU * j as f32 / sides as f32;
            let phase = 3. * angle - length * 148.;
            let axis = u * angle.cos() + v * angle.sin();
            let r = if rope {
                radius * (0.91 + 0.09 * phase.cos())
            } else {
                radius
            };
            pos.push((p + axis * r).to_array());
            let slope = if rope { phase.sin() * 0.34 } else { 0. };
            norm.push(
                (axis + slope * (tangent.cross(axis) - 0.7 * tangent))
                    .normalize()
                    .to_array(),
            );
            uv.push([length * 0.73, j as f32 / sides as f32]);
            if i > 0 && j > 0 {
                let d = pos.len() as u32 - 1;
                let a = d - sides - 2;
                idx.extend_from_slice(&[a, a + 1, d, a, d, d - 1]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, norm)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(idx))
}
pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
    mut lights: Query<&mut DirectionalLight>,
) {
    for mut light in &mut lights {
        light.shadows_enabled = true;
    }
    let mut finish = |file: Option<&'static str>, tint: Color, roughness: f32| {
        mats.add(StandardMaterial {
            base_color: tint,
            base_color_texture: file.map(|f| load_repeating(&assets, f)),
            perceptual_roughness: roughness,
            ..default()
        })
    };
    let plank = finish(
        Some("deck-study/weathered_brown_planks.png"),
        Color::linear_rgb(1.7, 1.12, 0.79),
        0.58,
    );
    let enamel = finish(None, Color::srgb(0.93, 0.9, 0.83), 0.34);
    let steel = finish(Some("deck-study/blue_metal_plate.png"), Color::WHITE, 0.5);
    let jute = finish(
        Some("deck-study/rusty_metal_02.png"),
        Color::srgb(0.98, 0.88, 0.74),
        0.92,
    );
    let bronze = finish(None, Color::srgb(0.35, 0.23, 0.13), 0.38);
    let mut place = |mesh: Mesh, mat: &Handle<StandardMaterial>| {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(ORIGIN),
        ));
    };
    let mut panel = |p: [f32; 3], size: [f32; 3], mat: &Handle<StandardMaterial>, row: usize| {
        let mut m = Mesh::from(Cuboid::from_size(Vec3::from(size)));
        if let Some(bevy::mesh::VertexAttributeValues::Float32x2(uv)) =
            m.attribute_mut(Mesh::ATTRIBUTE_UV_0)
        {
            for v in uv {
                if mat == &plank {
                    *v = [v[0], (row as f32 + 0.06 + v[1] * 0.86) / 13.];
                } else {
                    *v = [v[0] * size[0].max(size[2]), v[1] * size[1].max(0.2)];
                }
            }
        }
        place(m.transformed_by(Transform::from_translation(p.into())), mat);
    };
    panel([0., -0.055, 0.], [12., 0.11, 3.4], &steel, 0);
    panel([0., 0.16, -1.65], [12., 0.32, 0.09], &steel, 0);
    panel([0., 2.46, 0.42], [12., 0.08, 3.36], &enamel, 0);
    for z in [-1.18, -0.46, 0.26] {
        panel([0., 2.355, z], [12., 0.13, 0.065], &enamel, 0);
    }
    for i in 0..4 {
        panel(
            [-1.81, 0.52 + i as f32 * 0.128, -0.89],
            [1.51, 0.115, 0.047],
            &plank,
            i + 1,
        );
        panel(
            [-1.81, 0.415, -0.79 + i as f32 * 0.11],
            [1.51, 0.044, 0.105],
            &plank,
            i + 6,
        );
    }
    for x in [-2.44, -1.18] {
        panel([x, 0.5, -0.94], [0.052, 0.99, 0.065], &steel, 0);
        panel([x, 0.19, -0.47], [0.052, 0.38, 0.065], &steel, 0);
        panel([x, 0.365, -0.68], [0.056, 0.063, 0.56], &steel, 0);
    }
    let line = |a: [f32; 3], b: [f32; 3], r: f32| tube(&[a.into(), b.into()], r, false);
    for x in [-4.4, -2.6, -0.86, 1.15, 3.1, 5.] {
        place(line([x, 0.31, -1.65], [x, 1.035, -1.65], 0.026), &enamel);
        place(line([x, 0.3, -1.65], [x, 0.39, -1.65], 0.041), &steel);
    }
    for x in [-2.7, -1.42, 2.4, 4.4] {
        place(line([x, 0., -1.17], [x, 2.45, -1.17], 0.053), &enamel);
        for y in [0.06, 2.34] {
            place(
                line([x, y - 0.035, -1.17], [x, y + 0.035, -1.17], 0.076),
                &bronze,
            );
        }
    }
    for (y, r) in [(0.54, 0.013), (0.765, 0.013), (1.035, 0.044)] {
        place(line([-6., y, -1.65], [6., y, -1.65], r), &enamel);
    }
    for x in [-2.44, -1.18] {
        for i in 0..4 {
            let y = 0.52 + i as f32 * 0.128;
            place(
                Sphere::new(0.012)
                    .mesh()
                    .uv(12, 8)
                    .transformed_by(Transform::from_xyz(x, y, -0.865)),
                &bronze,
            );
        }
    }
    // Collared pipe joints and a brass-caged running light on the canopy beam.
    for x in [-2.6, -0.86, 1.15] {
        for dx in [-0.063, 0.063] {
            place(
                line(
                    [x + dx - 0.01, 1.035, -1.65],
                    [x + dx + 0.01, 1.035, -1.65],
                    0.047,
                ),
                &bronze,
            );
        }
        place(
            line([x - 0.058, 1.035, -1.65], [x + 0.058, 1.035, -1.65], 0.049),
            &enamel,
        );
    }
    place(
        line([-1.03, 2.16, -1.18], [-1.03, 2.3, -1.18], 0.089),
        &bronze,
    );
    place(
        Sphere::new(0.092)
            .mesh()
            .uv(24, 16)
            .transformed_by(Transform::from_xyz(-1.03, 2.116, -1.18)),
        &enamel,
    );
    for i in 0..8 {
        let t = i as f32 * TAU / 8.;
        let pt = |r: f32, y: f32| Vec3::new(-1.03 + t.cos() * r, y, -1.18 + t.sin() * r);
        place(
            tube(
                &[
                    pt(0.093, 2.17),
                    pt(0.098, 2.077),
                    pt(0.069, 2.035),
                    pt(0.012, 2.014),
                ],
                0.005,
                false,
            ),
            &bronze,
        );
    }
    let mut path = vec![];
    for i in 0..=900 {
        let t = i as f32 / 900.;
        let a = t * TAU * 5.;
        path.push(Vec3::new(
            -1.12 + t * 0.19,
            0.775 + 0.29 * a.cos(),
            -1.65 + 0.107 * a.sin(),
        ));
    }
    place(tube(&path, 0.018, true), &jute);
    let mut wrap = vec![];
    for i in 0..=300 {
        let t = i as f32 / 300.;
        let a = t * TAU * 3.;
        wrap.push(Vec3::new(
            -1.025 + 0.119 * a.cos(),
            0.894 + t * 0.093,
            -1.65 + 0.118 * a.sin(),
        ));
    }
    place(tube(&wrap, 0.016, true), &jute);
}
