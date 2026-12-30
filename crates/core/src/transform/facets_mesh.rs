//! Carrying a picture along with the planes of Perspective Warp.

use super::facets::{Facets, Spot};
use super::mesh::Mesh;
use super::mesh_build::{lattice, project};
use super::perspective::{Quad, solve};
use crate::geom::IRect;

pub(super) fn quad(q: [Spot; 4]) -> Quad {
    q.map(|p| (p[0], p[1]))
}

pub(super) fn far(a: Spot, b: Spot) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

pub(super) fn holds(q: &[Spot; 4], p: Spot) -> bool {
    let side = |i: usize| {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    (0..4).all(|i| side(i) >= 0.0) || (0..4).all(|i| side(i) <= 0.0)
}

/// The place on the outline of `q` that is nearest to `p`.
pub(super) fn nearest(q: &[Spot; 4], p: Spot) -> Spot {
    let on = |i: usize| {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = (d[0] * d[0] + d[1] * d[1]).max(1e-12);
        let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / long;
        let t = t.clamp(0.0, 1.0);
        [a[0] + d[0] * t, a[1] + d[1] * t]
    };
    let all = [0, 1, 2, 3].map(on);
    let best = all.iter().copied();
    best.min_by(|a, b| far(*a, p).total_cmp(&far(*b, p)))
        .unwrap_or(p)
}

/// One plane, ready to carry places.
pub(super) struct Way {
    quad: [Spot; 4],
    map: [f64; 9],
    /// The size of its last term in the middle of the plane.
    middle: f64,
}

impl Way {
    fn depth(&self, p: Spot) -> f64 {
        (self.map[6] * p[0] + self.map[7] * p[1] + self.map[8]) / self.middle
    }

    /// The plane goes on beyond its edge, but not to its horizon: from there
    /// on, places move as much as the edge nearest to them does.
    fn beyond(&self, p: Spot) -> Spot {
        let edge = nearest(&self.quad, p);
        let at = project(&self.map, edge).unwrap_or(edge);
        let along = [at[0] + p[0] - edge[0], at[1] + p[1] - edge[1]];
        let share = ((self.depth(p) - 0.2) / 0.3).clamp(0.0, 1.0);
        match project(&self.map, p).filter(|_| share > 0.0) {
            Some(q) => [0, 1].map(|k| along[k] + (q[k] - along[k]) * share),
            None => along,
        }
    }
}

impl Facets {
    /// Everything in `rect` follows the planes.
    pub fn mesh(&self, rect: IRect) -> Option<Mesh> {
        if rect.is_empty() || !self.sound() {
            return None;
        }
        let mut ways = Vec::new();
        for f in 0..self.faces.len() {
            let from = self.marked(f);
            let map = solve(&quad(from), &quad(self.moved(f)))?;
            let mid = [0, 1].map(|k| from.iter().map(|p| p[k]).sum::<f64>() / 4.0);
            let middle = map[6] * mid[0] + map[7] * mid[1] + map[8];
            ways.push(Way {
                quad: from,
                map,
                middle,
            });
        }
        let carry = |p: Spot| {
            if let Some(way) = ways.iter().find(|w| holds(&w.quad, p)) {
                return project(&way.map, p);
            }
            let (mut sum, mut all) = ([0.0; 2], 0.0);
            for way in &ways {
                let d = far(nearest(&way.quad, p), p);
                let share = 1.0 / (d * d + 1e-6);
                let q = way.beyond(p);
                sum = [sum[0] + q[0] * share, sum[1] + q[1] * share];
                all += share;
            }
            Some([sum[0] / all, sum[1] / all])
        };
        // One plane bends evenly; where planes meet the cells have to be
        // small for the fold to be sharp.
        let div = if ways.len() == 1 {
            24
        } else {
            (rect.w.max(rect.h) as usize / 12).clamp(48, 280)
        };
        let src = lattice(rect, div);
        let dst: Option<Vec<Spot>> = src.iter().map(|p| carry(*p)).collect();
        Mesh::new(div + 1, div + 1, src, dst?)
    }
}
