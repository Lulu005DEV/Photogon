//! The picture the inpainter works on: premultiplied pixels and a hole mask.

use super::busy::{Busy, WEIGHT};
use crate::filter::distance::distance_to;
use crate::geom::beside;

pub(super) type P = [f32; 4];

pub(super) struct Grid {
    pub w: usize,
    pub h: usize,
    pub px: Vec<P>,
    /// How busy it is around each pixel.
    pub busy: Vec<Busy>,
    pub hole: Vec<bool>,
    /// Pixels that are known but not to be copied. Empty when there are none.
    pub barred: Vec<bool>,
}

impl Grid {
    /// Half the size. A block that touches the hole is a hole, so a patch
    /// made of known pixels never contains a guess.
    pub fn half(&self) -> Self {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let mut px = vec![[0.0; 4]; w * h];
        let mut busy = vec![[0.0; 2]; w * h];
        let mut hole = vec![false; w * h];
        let mut barred = vec![false; self.barred.len().min(w * h)];
        for y in 0..h {
            for x in 0..w {
                let (mut sum, mut known, mut blocked) = ([0.0f32; 4], 0.0f32, false);
                let mut much = [0.0f32; 2];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((2 * x + dx).min(self.w - 1), (2 * y + dy).min(self.h - 1));
                    let i = sy * self.w + sx;
                    blocked |= self.hole[i];
                    if let (Some(to), Some(true)) = (barred.get_mut(y * w + x), self.barred.get(i))
                    {
                        *to = true;
                    }
                    if !self.hole[i] {
                        known += 1.0;
                        for (total, v) in sum.iter_mut().zip(self.px[i]) {
                            *total += v;
                        }
                        (0..2).for_each(|k| much[k] += self.busy[i][k]);
                    }
                }
                hole[y * w + x] = blocked;
                px[y * w + x] = sum.map(|v| v / known.max(1.0));
                busy[y * w + x] = much.map(|v| v / known.max(1.0));
            }
        }
        Self {
            w,
            h,
            px,
            busy,
            hole,
            barred,
        }
    }

    /// How unlike two pixels are, squared.
    pub fn unlike(&self, a: usize, b: usize) -> f32 {
        let (p, q) = (self.px[a], self.px[b]);
        let (m, n) = (self.busy[a], self.busy[b]);
        let color: f32 = (0..4).map(|k| (p[k] - q[k]) * (p[k] - q[k])).sum();
        color + ((m[0] - n[0]).powi(2) + (m[1] - n[1]).powi(2)) * WEIGHT
    }

    /// Fills this grid's hole from a half-size copy, smoothly.
    pub fn take_from(&mut self, coarse: &Self) {
        for i in (0..self.w * self.h).filter(|&i| self.hole[i]) {
            let (x, y) = ((i % self.w) as f32, (i / self.w) as f32);
            let (u, v) = ((x + 0.5) / 2.0 - 0.5, (y + 0.5) / 2.0 - 0.5);
            let (x0, y0) = (u.floor().max(0.0), v.floor().max(0.0));
            let (fx, fy) = ((u - x0).clamp(0.0, 1.0), (v - y0).clamp(0.0, 1.0));
            let at = |dx: f32, dy: f32| {
                let cx = ((x0 + dx) as usize).min(coarse.w - 1);
                let cy = ((y0 + dy) as usize).min(coarse.h - 1);
                (
                    coarse.px[cy * coarse.w + cx],
                    coarse.busy[cy * coarse.w + cx],
                )
            };
            let [(a, e), (b, f), (c, m), (d, n)] =
                [at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0), at(1.0, 1.0)];
            for k in 0..4 {
                let top = a[k] + (b[k] - a[k]) * fx;
                let bottom = c[k] + (d[k] - c[k]) * fx;
                self.px[i][k] = top + (bottom - top) * fy;
            }
            for k in 0..2 {
                let (top, bottom) = (e[k] + (f[k] - e[k]) * fx, m[k] + (n[k] - m[k]) * fx);
                self.busy[i][k] = top + (bottom - top) * fy;
            }
        }
    }

    /// A smooth guess for the hole: each hole pixel drifts to the average of
    /// its neighbours, with the known pixels held fixed.
    pub fn diffuse(&mut self) {
        let free: Vec<usize> = (0..self.w * self.h).filter(|&i| self.hole[i]).collect();
        let known: Vec<P> = self
            .px
            .iter()
            .zip(&self.hole)
            .filter(|p| !p.1)
            .map(|p| *p.0)
            .collect();
        let mut mean = [0.0f32; 4];
        for p in &known {
            for k in 0..4 {
                mean[k] += p[k] / known.len().max(1) as f32;
            }
        }
        for &i in &free {
            self.px[i] = mean;
        }
        let rounds = (self.w + self.h).clamp(40, 400);
        for _ in 0..rounds {
            for &i in &free {
                let (mut sum, mut n) = ([0.0f32; 4], 0.0f32);
                for j in beside(i, self.w, self.h) {
                    n += 1.0;
                    for (total, v) in sum.iter_mut().zip(self.px[j]) {
                        *total += v;
                    }
                }
                for (v, total) in self.px[i].iter_mut().zip(sum) {
                    *v += 1.5 * (total / n.max(1.0) - *v);
                }
            }
        }
    }

    /// How far the hole's innermost pixel is from the nearest known one.
    pub fn hole_depth(&self) -> f32 {
        let known: Vec<bool> = self.hole.iter().map(|h| !h).collect();
        let depth = distance_to(&known, self.w, self.h);
        depth
            .into_iter()
            .filter(|d| d.is_finite())
            .fold(0.0, f32::max)
    }
}
