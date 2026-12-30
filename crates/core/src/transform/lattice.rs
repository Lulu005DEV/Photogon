//! The surface of a Warp: one or more bicubic Bézier patches side by side.
//! Where patches meet they share their points.

use kurbo::Affine;
use serde::{Deserialize, Serialize};

use super::mesh::Mesh;
use super::mesh_build::{Grid, grid_point, identity_grid};
use crate::geom::IRect;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lattice {
    /// Where the patches begin and end across and down, 0 and 1 included.
    pub across: Vec<f64>,
    pub down: Vec<f64>,
    /// Control points row by row, `3n + 1` to a row for `n` patches.
    pub points: Vec<[f64; 2]>,
}

fn mix(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Four control points of a cubic cut in two at `t` (de Casteljau): seven.
fn cut(p: [[f64; 2]; 4], t: f64) -> [[f64; 2]; 7] {
    let (a, b, c) = (mix(p[0], p[1], t), mix(p[1], p[2], t), mix(p[2], p[3], t));
    let (d, e) = (mix(a, b, t), mix(b, c, t));
    [p[0], a, d, mix(d, e, t), e, c, p[3]]
}

/// The part that `t` falls in, and how far along it.
pub(super) fn part(edges: &[f64], t: f64) -> (usize, f64) {
    let last = edges.len() - 2;
    let i = edges[1..=last].iter().filter(|e| t >= **e).count();
    let (a, b) = (edges[i], edges[i + 1]);
    (i, ((t - a) / (b - a).max(1e-9)).clamp(0.0, 1.0))
}

impl Lattice {
    pub fn of(grid: &Grid) -> Self {
        Self {
            across: vec![0.0, 1.0],
            down: vec![0.0, 1.0],
            points: grid.to_vec(),
        }
    }

    pub fn even(rect: IRect) -> Self {
        Self::of(&identity_grid(rect))
    }

    /// How many points a row has.
    pub fn wide(&self) -> usize {
        3 * (self.across.len() - 1) + 1
    }

    pub fn high(&self) -> usize {
        3 * (self.down.len() - 1) + 1
    }

    fn patch(&self, i: usize, j: usize) -> Grid {
        let wide = self.wide();
        std::array::from_fn(|k| self.points[(3 * j + k / 4) * wide + 3 * i + k % 4])
    }

    /// Where the place (`u`, `v`) of the box lands, each from 0 to 1.
    pub fn at(&self, u: f64, v: f64) -> [f64; 2] {
        let ((i, s), (j, t)) = (part(&self.across, u), part(&self.down, v));
        grid_point(&self.patch(i, j), s, t)
    }

    /// `rect` with this surface.
    pub fn mesh(&self, rect: IRect, div: usize) -> Option<Mesh> {
        if rect.is_empty() {
            return None;
        }
        let place = |i: usize| i as f64 / div as f64;
        let all = || (0..=div).flat_map(|j| (0..=div).map(move |i| (i, j)));
        let src = all()
            .map(|(i, j)| {
                [
                    f64::from(rect.x) + f64::from(rect.w) * place(i),
                    f64::from(rect.y) + f64::from(rect.h) * place(j),
                ]
            })
            .collect();
        let dst = all().map(|(i, j)| self.at(place(i), place(j))).collect();
        Mesh::new(div + 1, div + 1, src, dst)
    }

    /// Cuts the patches at `u` with a line from top to bottom. The surface
    /// keeps its shape.
    pub fn split_across(&mut self, u: f64) {
        let (i, t) = part(&self.across, u);
        if !(0.02..=0.98).contains(&t) {
            return;
        }
        let (wide, from) = (self.wide(), 3 * i);
        let rows = self.points.chunks_exact(wide).flat_map(|row| {
            let own = std::array::from_fn(|k| row[from + k]);
            let mut out = row[..from].to_vec();
            out.extend(cut(own, t));
            out.extend(&row[from + 4..]);
            out
        });
        self.points = rows.collect();
        self.across.insert(i + 1, u);
    }

    /// The same with a line from left to right.
    pub fn split_down(&mut self, v: f64) {
        self.turn();
        self.split_across(v);
        self.turn();
    }

    /// Swaps across and down.
    fn turn(&mut self) {
        let (wide, high) = (self.wide(), self.high());
        self.points = (0..wide)
            .flat_map(|x| (0..high).map(move |y| y * wide + x))
            .map(|i| self.points[i])
            .collect();
        std::mem::swap(&mut self.across, &mut self.down);
    }

    /// The surface with `n` by `m` equal patches instead of those it has.
    pub fn regrid(&self, n: usize, m: usize) -> Self {
        let mut out = Self::fit(|u, v| self.at(u, v), n, m);
        if self.across.len() == 2 && self.down.len() == 2 {
            // Cutting keeps the shape to the last digit.
            out = self.clone();
            (1..n).for_each(|i| out.split_across(i as f64 / n as f64));
            (1..m).for_each(|i| out.split_down(i as f64 / m as f64));
        }
        out
    }

    /// A surface that goes through `f` at the thirds of every patch.
    pub fn fit(f: impl Fn(f64, f64) -> [f64; 2], n: usize, m: usize) -> Self {
        let edges = |n: usize| (0..=n).map(|i| i as f64 / n as f64).collect::<Vec<_>>();
        let (wide, high) = (3 * n + 1, 3 * m + 1);
        let at = |i: usize, of: usize| i as f64 / (of - 1) as f64;
        let mut points: Vec<[f64; 2]> = (0..wide * high)
            .map(|k| f(at(k % wide, wide), at(k / wide, high)))
            .collect();
        // From points on the curve to the points that pull it there.
        let pull = |p: &mut [[f64; 2]], a: usize, step: usize| {
            let q = [0, 1, 2, 3].map(|k| p[a + k * step]);
            let one = |x: usize| {
                let (q0, q1, q2, q3) = (q[0][x], q[1][x], q[2][x], q[3][x]);
                (
                    (-5.0 * q0 + 18.0 * q1 - 9.0 * q2 + 2.0 * q3) / 6.0,
                    (2.0 * q0 - 9.0 * q1 + 18.0 * q2 - 5.0 * q3) / 6.0,
                )
            };
            let (x, y) = (one(0), one(1));
            p[a + step] = [x.0, y.0];
            p[a + 2 * step] = [x.1, y.1];
        };
        for row in 0..high {
            (0..n).for_each(|i| pull(&mut points, row * wide + 3 * i, 1));
        }
        for column in 0..wide {
            (0..m).for_each(|j| pull(&mut points, 3 * j * wide + column, wide));
        }
        Self {
            across: edges(n),
            down: edges(m),
            points,
        }
    }

    pub fn moved(&self, map: Affine) -> Self {
        let mut out = self.clone();
        for p in &mut out.points {
            let q = map * kurbo::Point::new(p[0], p[1]);
            *p = [q.x, q.y];
        }
        out
    }
}

#[cfg(test)]
#[path = "lattice_tests.rs"]
mod tests;
