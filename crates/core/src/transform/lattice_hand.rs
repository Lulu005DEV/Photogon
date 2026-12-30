//! Moving a warp by hand: the surface itself, a point or a handle.

use super::lattice::{Lattice, part};

impl Lattice {
    /// The place of the box that lies nearest to `p`, if `p` is on the
    /// surface.
    pub fn place_of(&self, p: [f64; 2]) -> Option<(f64, f64)> {
        let away = |u: f64, v: f64| {
            let q = self.at(u, v);
            (q[0] - p[0]).hypot(q[1] - p[1])
        };
        const STEPS: usize = 24;
        let place = |i: usize| i as f64 / STEPS as f64;
        let mut best = (0.0, 0.0, f64::MAX);
        for (j, i) in (0..=STEPS).flat_map(|j| (0..=STEPS).map(move |i| (j, i))) {
            let d = away(place(i), place(j));
            if d < best.2 {
                best = (place(i), place(j), d);
            }
        }
        let mut reach = 1.0 / STEPS as f64;
        for _ in 0..12 {
            for (du, dv) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                let (u, v) = (best.0 + du * reach, best.1 + dv * reach);
                let (u, v) = (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
                let d = away(u, v);
                if d < best.2 {
                    best = (u, v, d);
                }
            }
            reach *= 0.6;
        }
        (best.2 < 2.0).then_some((best.0, best.1))
    }

    /// Pulls the surface at (`u`, `v`) by `by`: the control points around it
    /// give way by how much they count there.
    pub fn pull(&mut self, (u, v): (f64, f64), by: [f64; 2]) {
        let ((i, s), (j, t)) = (part(&self.across, u), part(&self.down, v));
        let one = |t: f64| {
            let r = 1.0 - t;
            [r * r * r, 3.0 * r * r * t, 3.0 * r * t * t, t * t * t]
        };
        let (a, b) = (one(s), one(t));
        let sum: f64 = b
            .iter()
            .flat_map(|b| a.iter().map(move |a| (a * b).powi(2)))
            .sum();
        let wide = self.wide();
        for k in 0..16 {
            let share = a[k % 4] * b[k / 4] / sum.max(1e-9);
            let p = &mut self.points[(3 * j + k / 4) * wide + 3 * i + k % 4];
            p[0] += by[0] * share;
            p[1] += by[1] * share;
        }
    }

    /// Moves control point `k`. A corner of a patch takes the handles around
    /// it along; a handle turns the one across from it, so that the surface
    /// stays smooth where patches meet.
    pub fn drag(&mut self, k: usize, by: [f64; 2]) {
        let (wide, high) = (self.wide(), self.high());
        let (x, y) = (k % wide, k / wide);
        let shift = |p: &mut [f64; 2]| *p = [p[0] + by[0], p[1] + by[1]];
        if x % 3 == 0 && y % 3 == 0 {
            for ny in y.saturating_sub(1)..=(y + 1).min(high - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(wide - 1) {
                    shift(&mut self.points[ny * wide + nx]);
                }
            }
            return;
        }
        shift(&mut self.points[k]);
        // The corner this handle belongs to, and the handle beyond it.
        let beyond = |v: usize, end: usize| match v % 3 {
            1 if v > 1 => Some((v - 1, v - 2)),
            2 if v + 2 < end => Some((v + 1, v + 2)),
            _ => None,
        };
        let turned = match (x % 3, y % 3) {
            (_, 0) => beyond(x, wide).map(|(c, o)| (y * wide + c, y * wide + o)),
            (0, _) => beyond(y, high).map(|(c, o)| (c * wide + x, o * wide + x)),
            _ => None,
        };
        if let Some((corner, other)) = turned {
            let (c, p, o) = (self.points[corner], self.points[k], self.points[other]);
            let from = [c[0] - p[0], c[1] - p[1]];
            let length = (o[0] - c[0]).hypot(o[1] - c[1]);
            let own = from[0].hypot(from[1]).max(1e-9);
            self.points[other] = [c[0] + from[0] / own * length, c[1] + from[1] / own * length];
        }
    }
}
