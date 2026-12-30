//! Resampling through a mesh: a grid of points that have moved. Distort,
//! Perspective, Warp and Puppet Warp all end up as one of these.

use kurbo::Point;
use rayon::prelude::*;

use super::resample::{MAX_AREA, Quality, Sampler, samples_for};
use crate::geom::IRect;

/// Rows of the result handled by one task.
const BAND: usize = 16;

/// A grid of `cols` × `rows` vertices. Each has a place in the source and a
/// place in the result; what lies between is stretched to fit.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub cols: usize,
    pub rows: usize,
    /// Where each vertex reads from, row by row, in source coordinates.
    pub src: Vec<[f64; 2]>,
    /// Where each vertex ends up on the canvas.
    pub dst: Vec<[f64; 2]>,
}

struct Triangle {
    dst: [[f64; 2]; 3],
    src: [[f64; 2]; 3],
    inverse_det: f64,
}

impl Mesh {
    pub fn new(cols: usize, rows: usize, src: Vec<[f64; 2]>, dst: Vec<[f64; 2]>) -> Option<Self> {
        let ok = cols >= 2 && rows >= 2 && src.len() == cols * rows && dst.len() == src.len();
        let finite = src
            .iter()
            .chain(&dst)
            .all(|p| p[0].is_finite() && p[1].is_finite());
        (ok && finite).then_some(Self {
            cols,
            rows,
            src,
            dst,
        })
    }

    /// The same mesh for a source plane whose origin sits at (`dx`, `dy`).
    pub fn shifted(&self, dx: i32, dy: i32) -> Self {
        let mut out = self.clone();
        for p in &mut out.src {
            *p = [p[0] - f64::from(dx), p[1] - f64::from(dy)];
        }
        out
    }

    /// The whole pixels the result covers.
    pub fn dest_rect(&self) -> IRect {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in &self.dst {
            (x0, y0) = (x0.min(p[0]), y0.min(p[1]));
            (x1, y1) = (x1.max(p[0]), y1.max(p[1]));
        }
        IRect::from_corners(
            (x0 + 1e-6).floor() as i32,
            (y0 + 1e-6).floor() as i32,
            (x1 - 1e-6).ceil() as i32,
            (y1 - 1e-6).ceil() as i32,
        )
    }

    fn triangles(&self) -> Vec<Triangle> {
        let mut out = Vec::new();
        for j in 0..self.rows - 1 {
            for i in 0..self.cols - 1 {
                let a = j * self.cols + i;
                let (b, c, d) = (a + 1, a + self.cols + 1, a + self.cols);
                for t in [[a, b, c], [a, c, d]] {
                    let dst = t.map(|k| self.dst[k]);
                    let det = (dst[1][1] - dst[2][1]) * (dst[0][0] - dst[2][0])
                        + (dst[2][0] - dst[1][0]) * (dst[0][1] - dst[2][1]);
                    if det.abs() > 1e-9 {
                        out.push(Triangle {
                            dst,
                            src: t.map(|k| self.src[k]),
                            inverse_det: 1.0 / det,
                        });
                    }
                }
            }
        }
        out
    }
}

impl Triangle {
    fn rows(&self) -> (f64, f64) {
        let ys = self.dst.map(|p| p[1]);
        (
            ys.iter().copied().fold(f64::MAX, f64::min),
            ys.iter().copied().fold(f64::MIN, f64::max),
        )
    }

    fn columns(&self) -> (f64, f64) {
        let xs = self.dst.map(|p| p[0]);
        (
            xs.iter().copied().fold(f64::MAX, f64::min),
            xs.iter().copied().fold(f64::MIN, f64::max),
        )
    }

    /// Where in the source the result position (`x`, `y`) reads, if the
    /// triangle covers it.
    fn read(&self, x: f64, y: f64) -> Option<Point> {
        let [a, b, c] = self.dst;
        let l0 = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) * self.inverse_det;
        let l1 = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) * self.inverse_det;
        let l2 = 1.0 - l0 - l1;
        let eps = -1e-7;
        (l0 >= eps && l1 >= eps && l2 >= eps).then(|| {
            let [s0, s1, s2] = self.src;
            Point::new(
                l0 * s0[0] + l1 * s1[0] + l2 * s2[0],
                l0 * s0[1] + l1 * s1[1] + l2 * s2[1],
            )
        })
    }
}

fn area(points: [[f64; 2]; 3]) -> f64 {
    let [a, b, c] = points;
    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0
}

/// `src` covers `from`; the mesh says where each part of it goes.
pub fn warp<const N: usize>(
    src: &[[f32; N]],
    from: IRect,
    mesh: &Mesh,
    quality: Quality,
) -> (IRect, Vec<[f32; N]>) {
    let to = mesh.dest_rect();
    let tris = mesh.triangles();
    if from.is_empty() || to.is_empty() || to.area() > MAX_AREA || tris.is_empty() {
        return (IRect::EMPTY, Vec::new());
    }
    let (before, after) = tris
        .iter()
        .fold((0.0, 0.0), |(s, d), t| (s + area(t.src), d + area(t.dst)));
    let stretch = (before / after.max(1e-9)).sqrt();
    let quality = quality.settled(stretch, to.area());
    let samples = samples_for(quality, stretch, false);
    let step = 1.0 / f64::from(samples);
    let sampler = Sampler { src, from, quality };
    let width = to.w as usize;
    let mut out = vec![[0.0f32; N]; to.area()];
    out.par_chunks_mut(width * BAND)
        .enumerate()
        .for_each(|(band, chunk)| {
            let first = to.y + (band * BAND) as i32;
            let last = first + (chunk.len() / width) as i32 - 1;
            let mut hits = vec![0u32; chunk.len()];
            for t in &tris {
                let (top, bottom) = t.rows();
                let (left, right) = t.columns();
                let rows = (top.floor() as i32).max(first)..=(bottom.ceil() as i32).min(last);
                let cols =
                    (left.floor() as i32).max(to.x)..=(right.ceil() as i32).min(to.right() - 1);
                for y in rows {
                    for x in cols.clone() {
                        let slot = (y - first) as usize * width + (x - to.x) as usize;
                        for j in 0..samples {
                            for i in 0..samples {
                                let px = f64::from(x) + (f64::from(i) + 0.5) * step;
                                let py = f64::from(y) + (f64::from(j) + 0.5) * step;
                                if let Some(at) = t.read(px, py) {
                                    let v = sampler.at(at);
                                    chunk[slot].iter_mut().zip(v).for_each(|(s, v)| *s += v);
                                    hits[slot] += 1;
                                }
                            }
                        }
                    }
                }
            }
            // Edges fade by the share of the pixel left uncovered; folds that
            // were covered twice are averaged.
            let full = samples * samples;
            for (px, &n) in chunk.iter_mut().zip(&hits) {
                let n = n.max(full) as f32;
                px.iter_mut().for_each(|v| *v /= n);
            }
        });
    (to, out)
}
