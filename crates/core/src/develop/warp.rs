//! Where each pixel of the finished picture comes from: crop, geometry and
//! the lens, undone in one step so that the picture is sampled only once.

use super::masks::Place;
use super::settings::{Develop, Geometry};
use super::space::Mat3;
use super::upright::{rotation, seen, upright};

#[derive(Clone, Debug)]
pub struct Warp {
    /// Size of the source and of the finished picture, in full pixels.
    pub from: (f32, f32),
    pub to: (f32, f32),
    center: (f32, f32),
    turn: (f32, f32),
    back: Mat3,
    scale: (f32, f32),
    shift: (f32, f32),
    bend: f32,
    straight: bool,
}

impl Warp {
    pub fn new(d: &Develop, size: (usize, usize)) -> Self {
        let from = (size.0 as f32, size.1 as f32);
        let g: &Geometry = &d.geometry;
        let own = if g.guides.is_empty() {
            [0.0; 3]
        } else {
            upright(&g.guides, from)
        };
        let ahead = rotation(
            own[0] - g.vertical / 100.0 * 0.45,
            own[1] + g.horizontal / 100.0 * 0.45,
            own[2] + g.rotate.to_radians(),
        );
        // A rotation is undone by its own rows and columns changed over.
        let back = std::array::from_fn(|i| std::array::from_fn(|j| ahead[j][i]));
        let (edges, angle) = d
            .crop
            .map_or(([0.0, 0.0, 1.0, 1.0], 0.0f32), |c| (c.edges, c.angle));
        let to = (
            ((edges[2] - edges[0]) * from.0).round().max(1.0),
            ((edges[3] - edges[1]) * from.1).round().max(1.0),
        );
        let stretch = 1.0 + g.aspect / 100.0 * 0.5;
        let scale = g.scale.clamp(10.0, 400.0) / 100.0;
        let mut out = Self {
            from,
            to,
            center: (
                (edges[0] + edges[2]) / 2.0 * from.0,
                (edges[1] + edges[3]) / 2.0 * from.1,
            ),
            turn: angle.to_radians().sin_cos(),
            back,
            scale: (scale, scale * stretch),
            shift: (g.shift[0] / 100.0, g.shift[1] / 100.0),
            bend: -d.optics.distortion / 100.0 * 0.3,
            straight: !d.moves(),
        };
        if g.fill {
            out.fill();
        }
        out
    }

    fn fill(&mut self) {
        let (plain, center, to, turn) = (self.scale, self.center, self.to, self.turn);
        // The whole frame has to be covered, whatever the crop.
        (self.center, self.to, self.turn) = (
            (self.from.0 / 2.0, self.from.1 / 2.0),
            self.from,
            (0.0, 1.0),
        );
        let covered = |w: &Self| {
            (0..=16).all(|i| {
                let t = i as f32 / 16.0;
                let (x, y) = (t * w.to.0, t * w.to.1);
                [(x, 0.0), (x, w.to.1), (0.0, y), (w.to.0, y)]
                    .iter()
                    .all(|&(x, y)| {
                        let (u, v) = w.source(x, y);
                        u >= -0.5 && v >= -0.5 && u <= w.from.0 + 0.5 && v <= w.from.1 + 0.5
                    })
            })
        };
        let (mut low, mut high) = (1.0f32, 8.0f32);
        for _ in 0..24 {
            let mid = (low + high) / 2.0;
            self.scale = (plain.0 * mid, plain.1 * mid);
            if covered(self) {
                high = mid;
            } else {
                low = mid;
            }
        }
        self.scale = (plain.0 * high, plain.1 * high);
        (self.center, self.to, self.turn) = (center, to, turn);
    }

    /// Nothing moves.
    pub fn is_straight(&self) -> bool {
        self.straight
    }

    /// From a place in the finished picture to one in the source, both in full
    /// pixels.
    pub fn source(&self, x: f32, y: f32) -> (f32, f32) {
        if self.straight {
            return (x, y);
        }
        let (dx, dy) = (x - self.to.0 / 2.0, y - self.to.1 / 2.0);
        let (sin, cos) = self.turn;
        let (fx, fy) = (
            self.center.0 + dx * cos - dy * sin,
            self.center.1 + dx * sin + dy * cos,
        );
        let half = self.from.0.max(self.from.1) / 2.0;
        let (cx, cy) = (self.from.0 / 2.0, self.from.1 / 2.0);
        let p = [
            ((fx - cx) / half - self.shift.0) / self.scale.0,
            ((fy - cy) / half - self.shift.1) / self.scale.1,
        ];
        let q = seen(&self.back, p);
        let r2 = (q[0] * q[0] + q[1] * q[1]) / (1.0 + (cx.min(cy) / half).powi(2));
        let k = 1.0 + self.bend * r2;
        (cx + q[0] * k * half, cy + q[1] * k * half)
    }

    /// The other way, by looking for it.
    pub fn output(&self, place: Place) -> (f32, f32) {
        let want = (place[0] * self.from.0, place[1] * self.from.1);
        let mut at = (
            want.0 - self.center.0 + self.to.0 / 2.0,
            want.1 - self.center.1 + self.to.1 / 2.0,
        );
        for _ in 0..12 {
            let f = |x: f32, y: f32| {
                let s = self.source(x, y);
                (s.0 - want.0, s.1 - want.1)
            };
            let e = f(at.0, at.1);
            let (a, b) = (f(at.0 + 1.0, at.1), f(at.0, at.1 + 1.0));
            let (ax, ay) = (a.0 - e.0, a.1 - e.1);
            let (bx, by) = (b.0 - e.0, b.1 - e.1);
            let det = ax * by - bx * ay;
            if det.abs() < 1e-6 || e.0.hypot(e.1) < 0.02 {
                break;
            }
            at.0 -= (e.0 * by - e.1 * bx) / det;
            at.1 -= (e.1 * ax - e.0 * ay) / det;
        }
        at
    }

    /// A place in the finished picture as a part of the source.
    pub fn place(&self, x: f32, y: f32) -> Place {
        let (u, v) = self.source(x, y);
        [u / self.from.0, v / self.from.1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::develop::settings::Crop;

    #[test]
    fn two_leaning_walls_stand_upright() {
        let mut d = Develop::default();
        d.geometry.guides = vec![[[0.3, 0.1], [0.2, 0.9]], [[0.7, 0.1], [0.8, 0.9]]];
        let w = Warp::new(&d, (1000, 800));
        for g in &d.geometry.guides {
            let (a, b) = (w.output(g[0]), w.output(g[1]));
            assert!((a.0 - b.0).abs() < 3.0, "{a:?} {b:?}");
        }
    }

    #[test]
    fn there_and_back_with_everything_on() {
        let mut d = Develop {
            crop: Some(Crop {
                edges: [0.1, 0.2, 0.8, 0.9],
                angle: 7.0,
            }),
            ..Develop::default()
        };
        d.geometry.vertical = 30.0;
        d.geometry.scale = 120.0;
        d.optics.distortion = 40.0;
        let w = Warp::new(&d, (600, 400));
        assert_eq!(w.to, (420.0, 280.0));
        let (u, v) = w.source(100.0, 90.0);
        let (x, y) = w.output([u / 600.0, v / 400.0]);
        assert!((x - 100.0).abs() < 0.1 && (y - 90.0).abs() < 0.1);
        d.geometry.fill = true;
        d.crop = None;
        let w = Warp::new(&d, (600, 400));
        for (x, y) in [(0.0, 0.0), (600.0, 0.0), (0.0, 400.0), (600.0, 400.0)] {
            let (u, v) = w.source(x, y);
            assert!(u > -1.0 && v > -1.0 && u < 601.0 && v < 401.0, "{u} {v}");
        }
    }
}
