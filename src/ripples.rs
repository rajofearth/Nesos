use bevy::prelude::*;

const N: usize = 32;
const CELL: f32 = 0.2;
const DT: f32 = 1. / 60.;

#[derive(Clone, Copy, Default)]
struct Cell {
    height: f32,
    velocity: f32,
    depth: f32,
}

#[derive(Default)]
pub struct Patch {
    origin: Option<IVec2>,
    cells: [[Cell; N]; N],
    elapsed: f32,
    remaining: f32,
}

impl Patch {
    // Copy overlapping cells in world space. Sample the bed only on new strips.
    fn center(&mut self, p: Vec2) {
        let origin = (p / CELL).floor().as_ivec2() - IVec2::splat(16);
        if self.origin == Some(origin) {
            return;
        }
        let old = self.cells;
        for (y, row) in self.cells.iter_mut().enumerate() {
            for (x, c) in row.iter_mut().enumerate() {
                let q = origin + IVec2::new(x as i32, y as i32);
                *c = self
                    .origin
                    .and_then(|base| {
                        let i = q - base;
                        old.get(i.y as usize)?.get(i.x as usize).copied()
                    })
                    .unwrap_or_else(|| {
                        let p = q.as_vec2() * CELL;
                        Cell {
                            depth: (-crate::world::height(p.x, p.y)).clamp(0., 0.9),
                            ..default()
                        }
                    });
            }
        }
        self.origin = Some(origin);
    }

    fn tick(&mut self) {
        // Linear shallow-water equation. Max Courant number is 0.25.
        let old = self.cells;
        for y in 1..N - 1 {
            for x in 1..N - 1 {
                let c = &mut self.cells[y][x];
                if c.depth == 0. {
                    continue;
                }
                let mut flux = 0.;
                for n in [old[y][x - 1], old[y][x + 1], old[y - 1][x], old[y + 1][x]] {
                    flux += c.depth.min(n.depth) * (n.height - c.height);
                }
                let edge = x.min(y).min(N - 1 - x).min(N - 1 - y);
                let damp = if edge < 4 { 0.78 } else { 0.97 };
                c.velocity = (c.velocity + (9.81 * DT / (CELL * CELL)) * flux) * damp;
                c.height = (c.height + c.velocity * DT) * damp;
            }
        }
        for row in &mut self.cells {
            for x in [0, N - 1] {
                row[x].height = 0.;
                row[x].velocity = 0.;
            }
        }
        for y in [0, N - 1] {
            for c in &mut self.cells[y] {
                c.height = 0.;
                c.velocity = 0.;
            }
        }
    }

    pub fn advance(&mut self, p: Vec2, hit: Option<Vec2>, dt: f32, out: &mut [Vec4; 513]) {
        if hit.is_some() {
            self.remaining = 3.;
        }
        if self.remaining <= 0. {
            return;
        }
        self.remaining -= dt;
        if self.remaining <= 0. {
            *self = Self::default();
            out[512] = Vec4::ZERO;
            return;
        }
        self.center(p);
        let base = self.origin.unwrap().as_vec2();
        if let Some(at) = hit {
            let local = at / CELL - base;
            for (y, row) in self.cells.iter_mut().enumerate() {
                for (x, c) in row.iter_mut().enumerate() {
                    let r2 = local.distance_squared(Vec2::new(x as f32, y as f32));
                    if c.depth > 0. && r2 < 6. {
                        c.velocity -= 1.45 * (1. - r2 * 0.64) * (-r2 * 0.85).exp();
                    }
                }
            }
        }
        self.elapsed += dt.min(0.1);
        while self.elapsed >= DT {
            self.tick();
            self.elapsed -= DT;
        }
        out[512] = (base * CELL)
            .extend(1. / CELL)
            .extend(self.remaining.min(1.));
        for y in 1..N - 1 {
            for x in 1..N - 1 {
                let i = y * N + x;
                let k = 2 * (i % 2);
                let h = |x: usize, y: usize| self.cells[y][x].height;
                out[i / 2][k] = (h(x - 1, y) - h(x + 1, y)) / (2. * CELL);
                out[i / 2][k + 1] = (h(x, y - 1) - h(x, y + 1)) / (2. * CELL);
            }
        }
    }
}

#[test]
fn wake_spreads_and_settles() {
    let mut patch = Patch::default();
    let mut out = [Vec4::ZERO; 513];
    patch.advance(Vec2::ZERO, Some(Vec2::ZERO), DT, &mut out);
    for _ in 0..15 {
        patch.advance(Vec2::ZERO, None, DT, &mut out);
    }
    assert!(patch.cells[16][19].height.abs() > 1e-6);
    let h = patch.cells[16][19].height;
    patch.center(Vec2::X * CELL);
    assert_eq!(patch.cells[16][18].height, h);
    for _ in 0..185 {
        patch.advance(Vec2::ZERO, None, DT, &mut out);
    }
    assert_eq!(out[512], Vec4::ZERO);
}

#[test]
fn dry_bank_blocks_waves() {
    let mut patch = Patch::default();
    for row in &mut patch.cells {
        for c in row.iter_mut() {
            c.depth = 0.8;
        }
        row[16].depth = 0.;
    }
    patch.cells[16][14].velocity = 1.;
    for _ in 0..50 {
        patch.tick();
    }
    assert!(
        patch
            .cells
            .iter()
            .all(|row| row[16..].iter().all(|c| c.height == 0.))
    );
}
