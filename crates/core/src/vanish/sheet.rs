//! From the corners to planes in space, and between the flat sheet and the
//! picture.

use super::matrix::{V3, cross, dot, length, scaled, sum};
use super::panel::Camera;
pub use super::panel::Panel;
use super::{Planes, Side};
use crate::transform::solve_corners;

/// The planes of `Planes`, ready to be used. A unit of the sheet is about a
/// pixel in the first plane.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub panels: Vec<Panel>,
    /// The corners were those of a rectangle seen by a likely camera.
    pub sound: bool,
    camera: Camera,
    /// The longer side of the first plane.
    long: f64,
}

impl Sheet {
    /// `None` when the corners do not make a four-sided shape that opens the
    /// right way round.
    pub fn new(planes: &Planes, (w, h): (u32, u32)) -> Option<Self> {
        let q = &planes.corners;
        let unit = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        if !crate::transform::is_four_sided(q) {
            return None;
        }
        let m = solve_corners(&unit, q)?;
        let center = (f64::from(w) / 2.0, f64::from(h) / 2.0);
        let col = |i: usize| -> V3 {
            let z = m[6 + i];
            [m[i] - center.0 * z, m[3 + i] - center.1 * z, z]
        };
        let (a, b, c) = (col(0), col(1), col(2));
        let most = f64::from(w.max(h));
        let square = -(a[0] * b[0] + a[1] * b[1]) / (a[2] * b[2]);
        let likely = square.is_finite() && square > 0.0;
        let f = if likely { square.sqrt() } else { most * 1.4 };
        let (low, high) = (most * 0.25, most * 12.0);
        let sound = likely && (low..=high).contains(&f) || (a[2] * b[2]).abs() < 1e-7 / most;
        let f = f.clamp(low, high);
        let ray = |v: V3| [v[0] / f, v[1] / f, v[2]];
        let (mut across, mut down, mut origin) = (ray(a), ray(b), ray(c));
        if origin[2] < 0.0 {
            (across, down, origin) = (
                scaled(across, -1.0),
                scaled(down, -1.0),
                scaled(origin, -1.0),
            );
        }
        // As many units as the plane has pixels in the picture.
        let area: f64 = (0..4)
            .map(|i| q[i].0 * q[(i + 1) % 4].1 - q[(i + 1) % 4].0 * q[i].1)
            .sum::<f64>()
            .abs()
            / 2.0;
        let (la, lb) = (length(across), length(down));
        let units = (area / (la * lb)).sqrt();
        let (wide, tall) = (la * units, lb * units);
        let camera = Camera { f, center };
        let axes = (scaled(across, 1.0 / wide), scaled(down, 1.0 / tall), origin);
        let first = Panel::new(camera, [0.0, 0.0, wide, tall], axes)?;
        let mut out = Self {
            panels: vec![first],
            sound,
            camera,
            long: wide.max(tall),
        };
        for wing in &planes.wings {
            let panel = out.folded(wing.on, wing.side, wing.angle, wing.length)?;
            out.panels.push(panel);
        }
        Some(out)
    }

    /// A plane folded off side `side` of plane `on`.
    pub fn folded(&self, on: usize, side: Side, angle: f64, length: f64) -> Option<Panel> {
        let p = self.panels.get(on)?;
        let long = (length * self.long).max(1.0);
        let [l, t, r, b] = p.area;
        // Away from the viewer.
        let mut normal = cross(p.across, p.down);
        let size = self::length(normal);
        normal = scaled(normal, 1.0 / size);
        if dot(normal, p.origin) < 0.0 {
            normal = scaled(normal, -1.0);
        }
        let (sin, cos) = angle.to_radians().sin_cos();
        let turn = |out: V3| {
            let unit = self::length(out);
            sum(scaled(out, cos), scaled(normal, sin * unit))
        };
        let (area, axes) = match side {
            Side::Right => {
                let d = turn(p.across);
                let o = sum(p.origin, sum(scaled(p.across, r), scaled(d, -r)));
                ([r, t, r + long, b], (d, p.down, o))
            }
            Side::Left => {
                let d = scaled(turn(scaled(p.across, -1.0)), -1.0);
                let o = sum(p.origin, sum(scaled(p.across, l), scaled(d, -l)));
                ([l - long, t, l, b], (d, p.down, o))
            }
            Side::Bottom => {
                let d = turn(p.down);
                let o = sum(p.origin, sum(scaled(p.down, b), scaled(d, -b)));
                ([l, b, r, b + long], (p.across, d, o))
            }
            Side::Top => {
                let d = scaled(turn(scaled(p.down, -1.0)), -1.0);
                let o = sum(p.origin, sum(scaled(p.down, t), scaled(d, -t)));
                ([l, t - long, r, t], (p.across, d, o))
            }
        };
        Panel::new(self.camera, area, axes)
    }

    /// The length that brings the far edge of a wing nearest to a place in the
    /// picture, and how near that is in pixels.
    pub fn reach(&self, on: usize, side: Side, angle: f64, to: (f64, f64)) -> (f64, f64) {
        let off = |length: f64| {
            let far = self.folded(on, side, angle, length).and_then(|p| {
                let [a, b] = p.side(side);
                p.out((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
            });
            far.map_or(f64::MAX, |q| (q.0 - to.0).hypot(q.1 - to.1))
        };
        let steps = (1..=160).map(|i| 0.01 * 1.045f64.powi(i));
        let near = steps.min_by(|a, b| off(*a).total_cmp(&off(*b)));
        let near = near.unwrap_or(1.0);
        let fine = (-10..=10).map(|i| near * (1.0 + f64::from(i) * 0.0045));
        let best = fine.min_by(|a, b| off(*a).total_cmp(&off(*b)));
        let best = best.unwrap_or(near);
        (best, off(best))
    }

    /// The plane at a place in the picture and where that is on the sheet.
    /// What was folded last lies on top.
    pub fn find(&self, x: f64, y: f64) -> Option<(usize, f64, f64)> {
        self.panels.iter().enumerate().rev().find_map(|(i, p)| {
            let (u, v) = p.back(x, y)?;
            p.holds(u, v).then_some((i, u, v))
        })
    }

    /// The plane that a place on the sheet belongs to: the one it is in, or
    /// the nearest.
    pub fn panel_at(&self, u: f64, v: f64) -> &Panel {
        let far = |p: &Panel| {
            let [l, t, r, b] = p.area;
            (l - u).max(u - r).max(0.0) + (t - v).max(v - b).max(0.0)
        };
        let near = |a: &&Panel, b: &&Panel| far(a).total_cmp(&far(b));
        self.panels.iter().min_by(near).unwrap_or(&self.panels[0])
    }

    pub fn out(&self, u: f64, v: f64) -> Option<(f64, f64)> {
        self.panel_at(u, v).out(u, v)
    }

    /// Pixels of the picture to a unit of the sheet, about (`u`, `v`).
    pub fn scale(&self, u: f64, v: f64) -> f64 {
        let p = self.panel_at(u, v);
        let d = self.long * 0.002;
        let at = |u, v| p.out(u, v).unwrap_or((0.0, 0.0));
        let (o, a, b) = (at(u, v), at(u + d, v), at(u, v + d));
        let turn = (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
        turn.abs().sqrt() / d
    }

    /// How large the first plane is, for grids and the like.
    pub fn long(&self) -> f64 {
        self.long
    }
}
