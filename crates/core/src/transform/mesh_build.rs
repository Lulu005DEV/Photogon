//! Making meshes: from four corners, from a grid of control points, or from
//! pins that were dragged.

use super::mesh::Mesh;
use super::perspective::{Quad, is_convex, solve};
use crate::geom::IRect;

fn corners(rect: IRect) -> Quad {
    let (x, y) = (f64::from(rect.x), f64::from(rect.y));
    let (r, b) = (f64::from(rect.right()), f64::from(rect.bottom()));
    [(x, y), (r, y), (r, b), (x, b)]
}

/// `(div + 1)` × `(div + 1)` points spread over `rect`.
pub(super) fn lattice(rect: IRect, div: usize) -> Vec<[f64; 2]> {
    let (x, y) = (f64::from(rect.x), f64::from(rect.y));
    let (w, h) = (f64::from(rect.w), f64::from(rect.h));
    let at = |k: usize| k as f64 / div as f64;
    (0..=div)
        .flat_map(|j| (0..=div).map(move |i| [x + w * at(i), y + h * at(j)]))
        .collect()
}

pub(super) fn project(h: &[f64; 9], p: [f64; 2]) -> Option<[f64; 2]> {
    let z = h[6] * p[0] + h[7] * p[1] + h[8];
    (z.abs() > 1e-9).then(|| {
        [
            (h[0] * p[0] + h[1] * p[1] + h[2]) / z,
            (h[3] * p[0] + h[4] * p[1] + h[5]) / z,
        ]
    })
}

/// Everything in `rect` follows the perspective that sends the corners of
/// `from` to the corners of `to`; both must be proper four-sided shapes.
pub fn perspective_mesh(rect: IRect, from: &Quad, to: &Quad, div: usize) -> Option<Mesh> {
    if rect.is_empty() || !is_convex(from) || !is_convex(to) {
        return None;
    }
    let h = solve(from, to)?;
    let src = lattice(rect, div);
    let dst: Option<Vec<[f64; 2]>> = src.iter().map(|&p| project(&h, p)).collect();
    Mesh::new(div + 1, div + 1, src, dst?)
}

/// `rect` stretched so that its corners land on `to`. Skew, Distort and
/// Perspective are this with different rules for moving the corners.
pub fn quad_mesh(rect: IRect, to: &Quad, div: usize) -> Option<Mesh> {
    perspective_mesh(rect, &corners(rect), to, div)
}

/// Control points of a Warp: four by four, row by row.
pub type Grid = [[f64; 2]; 16];

/// The grid as it is before anything moves: evenly spread over `rect`.
pub fn identity_grid(rect: IRect) -> Grid {
    let (x, y) = (f64::from(rect.x), f64::from(rect.y));
    let (w, h) = (f64::from(rect.w), f64::from(rect.h));
    std::array::from_fn(|k| [x + w * (k % 4) as f64 / 3.0, y + h * (k / 4) as f64 / 3.0])
}

fn bernstein(t: f64) -> [f64; 4] {
    let u = 1.0 - t;
    [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t]
}

/// Where the point at (`u`, `v`), each from 0 to 1, of the box lands: the
/// grid is a bicubic Bézier patch, so the surface is pulled towards each
/// point and passes through the four corners.
pub fn grid_point(grid: &Grid, u: f64, v: f64) -> [f64; 2] {
    let (bu, bv) = (bernstein(u), bernstein(v));
    let mut out = [0.0; 2];
    for (j, wv) in bv.iter().enumerate() {
        for (i, wu) in bu.iter().enumerate() {
            let p = grid[j * 4 + i];
            out[0] += p[0] * wu * wv;
            out[1] += p[1] * wu * wv;
        }
    }
    out
}

/// `rect` warped by the grid.
pub fn grid_mesh(rect: IRect, grid: &Grid, div: usize) -> Option<Mesh> {
    if rect.is_empty() {
        return None;
    }
    let src = lattice(rect, div);
    let dst = (0..=div)
        .flat_map(|j| (0..=div).map(move |i| (i, j)))
        .map(|(i, j)| grid_point(grid, i as f64 / div as f64, j as f64 / div as f64))
        .collect();
    Mesh::new(div + 1, div + 1, src, dst)
}

/// A pin of a Puppet Warp: where it was put, and where it was dragged to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    pub from: [f64; 2],
    pub to: [f64; 2],
}

/// Where `p` goes when the pins are moved. This is "moving least squares"
/// with rigid motion (Schaefer, McPhail and Warren, 2006): each point turns
/// and moves as the nearby pins do, without being sheared or scaled.
pub fn puppet_point(pins: &[Pin], p: [f64; 2]) -> [f64; 2] {
    let mut total = 0.0;
    let (mut from, mut to) = ([0.0; 2], [0.0; 2]);
    let mut weights = Vec::with_capacity(pins.len());
    for pin in pins {
        let d = (pin.from[0] - p[0]).powi(2) + (pin.from[1] - p[1]).powi(2);
        if d < 1e-9 {
            return pin.to;
        }
        let w = 1.0 / d;
        weights.push(w);
        total += w;
        for k in 0..2 {
            from[k] += w * pin.from[k];
            to[k] += w * pin.to[k];
        }
    }
    if total <= 0.0 {
        return p;
    }
    from = from.map(|v| v / total);
    to = to.map(|v| v / total);
    // The pins' turn, as a complex number: the sum of q̂ · conj(p̂).
    let (mut re, mut im) = (0.0, 0.0);
    for (pin, w) in pins.iter().zip(&weights) {
        let (px, py) = (pin.from[0] - from[0], pin.from[1] - from[1]);
        let (qx, qy) = (pin.to[0] - to[0], pin.to[1] - to[1]);
        re += w * (qx * px + qy * py);
        im += w * (qy * px - qx * py);
    }
    let (vx, vy) = (p[0] - from[0], p[1] - from[1]);
    let (zx, zy) = (re * vx - im * vy, re * vy + im * vx);
    let size = zx.hypot(zy);
    if size < 1e-9 {
        return [vx + to[0], vy + to[1]];
    }
    let keep = vx.hypot(vy) / size;
    [to[0] + zx * keep, to[1] + zy * keep]
}

/// `rect` pushed around by the pins.
pub fn puppet_mesh(rect: IRect, pins: &[Pin], div: usize) -> Option<Mesh> {
    if rect.is_empty() || pins.is_empty() {
        return None;
    }
    let src = lattice(rect, div);
    let dst = src.iter().map(|&p| puppet_point(pins, p)).collect();
    Mesh::new(div + 1, div + 1, src, dst)
}
