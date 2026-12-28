//! Linear shallow water on a moving staggered grid. Cell centres carry surface
//! elevation and foam, east/south faces carry depth-integrated discharge.
use super::{coastal_boulder_specs, coastal_shore_z, terrain_height};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const N: usize = 128;
const DX: f32 = 0.25;
const STEP: f32 = 1.0 / 30.0;
const RATIO: f32 = STEP / DX;
// sqrt(g * depth) * STEP / DX <= 0.60, below the 2D CFL bound 1/sqrt(2).
const MAX_DEPTH: f32 = 2.0;

#[derive(Clone, Copy, Default)]
struct Cell {
    depth: f32,
    h: f32,
    flux: Vec2,
    foam: f32,
}

#[derive(Resource)]
pub(super) struct Surf {
    pub(super) texture: Handle<Image>,
    cells: Vec<Cell>,
    scratch: Vec<Cell>,
    origin: Option<IVec2>,
    accumulator: f32,
    tick: u32,
    last: Option<Vec2>,
}

impl Surf {
    pub(super) fn new(images: &mut Assets<Image>) -> Self {
        let texture = images.add(Image::new_fill(
            Extent3d {
                width: N as u32,
                height: N as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[128, 128, 128, 0],
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        ));
        Self {
            texture,
            cells: vec![Cell::default(); N * N],
            scratch: vec![Cell::default(); N * N],
            origin: None,
            accumulator: 0.0,
            tick: 0,
            last: None,
        }
    }

    fn recenter(&mut self, origin: IVec2) {
        let delta = self
            .origin
            .map_or(IVec2::splat(N as i32), |old| origin - old);
        if delta == IVec2::ZERO {
            return;
        }
        let rocks: Vec<_> = coastal_boulder_specs()
            .iter()
            .map(|s| {
                let center = Vec2::new(s.x, coastal_shore_z(s.x) + s.dz_offset);
                let r = (s.scale.x + s.scale.z) * 0.46;
                (center, r * r)
            })
            .collect();
        for y in 0..N {
            for x in 0..N {
                let xy = IVec2::new(x as i32, y as i32);
                let src = xy + delta;
                self.scratch[y * N + x] = if src.min_element() >= 0 && src.max_element() < N as i32
                {
                    self.cells[src.y as usize * N + src.x as usize]
                } else {
                    let p = ((origin + xy).as_vec2() + Vec2::splat(0.5)) * DX;
                    let bed = if p.y >= coastal_shore_z(p.x) - 34.0 {
                        super::super::apply_coastal_shelf(p, 0.0)
                    } else {
                        terrain_height(p)
                    };
                    let blocked =
                        bed >= -0.025 || rocks.iter().any(|(c, r2)| c.distance_squared(p) < *r2);
                    Cell {
                        depth: if blocked {
                            0.0
                        } else {
                            (-bed).clamp(0.10, MAX_DEPTH)
                        },
                        ..default()
                    }
                };
            }
        }
        std::mem::swap(&mut self.cells, &mut self.scratch);
        // The outer ring is an open boundary, including after a camera shift.
        for k in 0..N {
            for i in [k, N * (N - 1) + k, k * N, k * N + N - 1] {
                self.cells[i].h = 0.0;
                self.cells[i].foam = 0.0;
                self.scratch[i].foam = 0.0;
            }
        }
        self.origin = Some(origin);
    }

    fn wake(&mut self, p: Vec2, speed: f32) {
        let Some(origin) = self.origin else { return };
        let at = p / DX - origin.as_vec2() - Vec2::splat(0.5);
        let strength = (speed * 0.20).clamp(0.0, 1.0);
        for y in (at.y as i32 - 4).max(1)..=(at.y as i32 + 4).min(N as i32 - 2) {
            for x in (at.x as i32 - 4).max(1)..=(at.x as i32 + 4).min(N as i32 - 2) {
                let c = &mut self.cells[y as usize * N + x as usize];
                if c.depth == 0.0 {
                    continue;
                }
                let r2 = at.distance_squared(Vec2::new(x as f32, y as f32)) * 0.36;
                // The raised outer ring balances the displaced inner volume.
                let w = (-r2).exp() * strength;
                c.h += 0.075 * (r2 - 1.0) * w;
                c.foam = c.foam.max(0.95 * w);
            }
        }
    }

    fn step(&mut self, wind: f32, rain: f32) {
        self.tick = self.tick.wrapping_add(1);
        let t = self.tick as f32 * STEP;
        let org = self.origin.unwrap_or_default().as_vec2() * DX;
        let a = &mut self.cells;
        // Incoming swell drives a narrow offshore strip. World phase survives scrolling.
        if wind > 0.0 {
            for x in 1..N - 1 {
                let i = (N - 7) * N + x;
                let phase = (org.x + x as f32 * DX) * 0.37 + (org.y + (N - 7) as f32 * DX) * 0.74;
                let target =
                    (phase + t * 2.45).sin() * 0.095 + (t * 3.65 - phase * 0.58).sin() * 0.042;
                a[i].h += (target * wind.min(1.5) - a[i].h) * 0.26 * a[i].depth.min(1.0);
            }
        }
        let mut seed = self.tick;
        for _ in 0..(rain * 34.0) as usize {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let i = (seed >> 10) as usize % (N * N);
            if i / N > 0 && i / N < N - 1 && i % N > 0 && i % N < N - 1 && a[i].depth > 0.0 {
                a[i].h -= 0.015;
            }
        }
        // A face adjoining dry ground has zero transport, reflecting waves at rocks.
        for y in 0..N - 1 {
            for x in 0..N - 1 {
                let i = y * N + x;
                let c = a[i];
                let face = |n: Cell, q: f32| {
                    let d = c.depth.min(n.depth);
                    if d == 0.0 {
                        0.0
                    } else {
                        (q - 9.81 * RATIO * d * (n.h - c.h)) * 0.984
                    }
                };
                a[i].flux = Vec2::new(face(a[i + 1], c.flux.x), face(a[i + N], c.flux.y));
            }
        }
        for y in 1..N - 1 {
            for x in 1..N - 1 {
                let i = y * N + x;
                let c = a[i];
                if c.depth == 0.0 {
                    continue;
                }
                let left = a[i - 1].flux.x;
                let up = a[i - N].flux.y;
                let rise = RATIO * (left + up - c.flux.x - c.flux.y);
                let edge = x.min(y).min(N - 1 - x).min(N - 1 - y) as f32;
                let sponge = 1.0 - 0.25 * (1.0 - edge / 7.0).max(0.0).powi(2);
                let lim = (0.7 * c.depth).min(0.31);
                a[i].h = ((c.h + rise) * sponge).clamp(-lim, lim);
                // Semi-Lagrangian foam transport, bounded to adjacent fluid cells.
                let v = ((c.flux + Vec2::new(left, up)) * (0.5 * RATIO / c.depth))
                    .clamp(Vec2::splat(-0.45), Vec2::splat(0.45));
                let fx = if v.x > 0.0 { i - 1 } else { i + 1 };
                let fy = if v.y > 0.0 { i - N } else { i + N };
                let carried =
                    c.foam + (a[fx].foam - c.foam) * v.x.abs() + (a[fy].foam - c.foam) * v.y.abs();
                let white = ((rise / c.depth - 0.022) * 8.0).clamp(0.0, 1.0);
                self.scratch[i].foam = (carried * 0.976).max(white) * sponge;
            }
        }
        for (c, next) in a.iter_mut().zip(&self.scratch) {
            if c.depth > 0.0 {
                c.foam = next.foam;
            }
        }
    }

    fn encode(&self, bytes: &mut [u8]) {
        let a = &self.cells;
        for y in 1..N - 1 {
            for x in 1..N - 1 {
                let i = y * N + x;
                let c = a[i];
                let h = |j: usize| {
                    if c.depth > 0.0 && a[j].depth > 0.0 {
                        a[j].h
                    } else {
                        c.h
                    }
                };
                let pack = |v: f32| (128.5 + v * 400.0) as u8;
                bytes[4 * i..4 * i + 4].copy_from_slice(&[
                    pack(c.h),
                    pack(h(i + 1) - h(i - 1)),
                    pack(h(i + N) - h(i - N)),
                    (c.foam * 255.0) as u8,
                ]);
            }
        }
    }

    pub(super) fn advance(
        &mut self,
        images: &mut Assets<Image>,
        cam: Vec3,
        contact: Option<Vec4>,
        dt: f32,
        wind: f32,
        rain: f32,
    ) -> Vec4 {
        if cam.z < 300.0 || cam.y > 42.0 {
            self.origin = None;
            self.last = None;
            return Vec4::ZERO;
        }
        self.accumulator += dt.min(0.1);
        if self.accumulator >= STEP {
            let center = (cam.xz() / (8.0 * DX)).round().as_ivec2() * 8;
            self.recenter(center - IVec2::splat(N as i32 / 2));
            let steps = (self.accumulator / STEP) as usize;
            let end = contact.map(|c| c.xy());
            for k in 1..=steps {
                if let (Some(p), Some(start)) = (end, self.last) {
                    let moved = p.distance(start);
                    if moved < 3.0 && moved > 0.001 {
                        self.wake(
                            start.lerp(p, k as f32 / steps as f32),
                            moved / (steps as f32 * STEP),
                        );
                    }
                }
                self.step(wind, rain);
                self.accumulator -= STEP;
            }
            self.last = end;
            if let Some(data) = images
                .get_mut(&self.texture)
                .and_then(|img| img.data.as_mut())
            {
                self.encode(data);
            }
        }
        self.origin.map_or(Vec4::ZERO, |o| {
            let p = o.as_vec2() * DX;
            Vec4::new(p.x, p.y, 1.0 / (N as f32 * DX), 1.0)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool() -> Surf {
        let mut sim = Surf::new(&mut Assets::default());
        sim.cells.fill(Cell {
            depth: 1.0,
            ..default()
        });
        sim.origin = Some(IVec2::ZERO);
        sim
    }

    #[test]
    fn wake_spreads_then_damps_and_cannot_cross_a_rock_wall() {
        let mut sim = pool();
        for y in 0..N {
            sim.cells[y * N + 70].depth = 0.0;
        }
        sim.wake(Vec2::splat(64.5 * DX), 5.0);
        let max_h = |s: &Surf| s.cells.iter().map(|c| c.h.abs()).fold(0.0, f32::max);
        let initial = max_h(&sim);
        assert!(initial > 0.05);
        for _ in 0..22 {
            sim.step(0.0, 0.0);
        }
        assert!(sim.cells[64 * N + 56].h.abs() > 0.00001);
        assert!(sim.cells[64 * N + 64].foam > 0.0);
        for _ in 0..160 {
            sim.step(0.0, 0.0);
        }
        assert!(max_h(&sim) < initial * 0.15);
        for row in sim.cells.chunks_exact(N) {
            assert!(row[70..].iter().all(|c| c.h == 0.0 && c.foam == 0.0));
        }
    }

    #[test]
    fn scroll_preserves_world_space_height_and_foam() {
        let mut sim = pool();
        sim.cells[64 * N + 64].h = 0.05;
        sim.cells[64 * N + 64].foam = 0.25;
        sim.recenter(IVec2::new(8, -8));
        let c = sim.cells[72 * N + 56];
        assert_eq!((c.h, c.foam), (0.05, 0.25));
    }

    #[test]
    fn coast_texture_is_neutral_at_rest_and_disabled_inland() {
        let mut images = Assets::default();
        let mut sim = Surf::new(&mut images);
        let map = sim.advance(
            &mut images,
            Vec3::new(-36.0, 1.8, 378.0),
            None,
            STEP,
            0.0,
            0.0,
        );
        assert_eq!(map.w, 1.0);
        assert!(
            images
                .get(&sim.texture)
                .unwrap()
                .data
                .as_ref()
                .unwrap()
                .chunks_exact(4)
                .all(|rgba| rgba == [128, 128, 128, 0])
        );
        assert_eq!(
            sim.advance(&mut images, Vec3::ZERO, None, STEP, 1.0, 1.0),
            Vec4::ZERO
        );
    }
}
