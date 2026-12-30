//! Putting the light of several exposures together, without what moved.

use super::hdr_curve::{Curves, read, trust};
use crate::depth::{Depth, Px};
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::tile::Pixels;
use crate::transfer::{linear_to_srgb, srgb_to_linear};
use rayon::prelude::*;

pub(super) struct Job<'a> {
    pub(super) doc: &'a Document,
    pub(super) ids: &'a [LayerId],
    /// The logarithm of how much light each had.
    pub(super) light: Vec<f32>,
    pub(super) curves: Curves,
    pub(super) base: usize,
    pub(super) rect: IRect,
}

/// The ghosts are looked for in blocks of this many pixels.
pub(super) const BLOCK: i32 = 8;

impl Job<'_> {
    /// The logarithm of the light in each channel, by one picture.
    fn lit(&self, i: usize, p: &Px) -> [f32; 3] {
        [0, 1, 2].map(|k| read(&self.curves[k], p[k]) - self.light[i])
    }

    /// For each picture, how much of each block is to be left out, 0 to 1.
    pub(super) fn ghosts(&self) -> Vec<Vec<f32>> {
        let (cols, rows) = (
            (self.rect.w + BLOCK - 1) / BLOCK,
            (self.rect.h + BLOCK - 1) / BLOCK,
        );
        let blocks = |i: usize| -> Vec<Px> {
            (0..rows)
                .into_par_iter()
                .flat_map_iter(|y| {
                    let rect = IRect::new(self.rect.x, self.rect.y + y * BLOCK, self.rect.w, BLOCK);
                    let layer = self.doc.layer(self.ids[i]);
                    let px = layer.map(|l| l.read_canvas(rect)).unwrap_or_default();
                    (0..cols).map(move |x| {
                        let mut sum = [0.0f32; 4];
                        let mut n = 0.0f32;
                        for (k, p) in px.iter().enumerate() {
                            if (k as i32 % rect.w) / BLOCK == x && p[3] > 0.99 {
                                (0..4).for_each(|c| sum[c] += p[c]);
                                n += 1.0;
                            }
                        }
                        sum.map(|v| v / n.max(1.0))
                    })
                })
                .collect()
        };
        let base = blocks(self.base);
        let fine = |v: f32| (0.03..0.96).contains(&v);
        (0..self.ids.len())
            .map(|i| {
                if i == self.base {
                    return vec![0.0; (cols * rows) as usize];
                }
                let own = blocks(i);
                let odd: Vec<f32> = own
                    .iter()
                    .zip(&base)
                    .map(|(a, b)| {
                        let (la, lb) = (self.lit(i, a), self.lit(self.base, b));
                        let mut most = 0.0f32;
                        for k in 0..3 {
                            if fine(a[k]) && fine(b[k]) {
                                most = most.max((la[k] - lb[k]).abs());
                            } else if fine(b[k]) {
                                // It is at an end: is it where it should be?
                                let should = lb[k] + self.light[i];
                                let c = &self.curves[k];
                                let wrong = if a[k] > 0.5 {
                                    c[245] - should
                                } else {
                                    should - c[10]
                                };
                                most = most.max(wrong);
                            }
                        }
                        ((most - 0.22) / 0.2).clamp(0.0, 1.0)
                    })
                    .collect();
                // Grown and softened a little.
                let at = |v: &[f32], x: i32, y: i32| {
                    v[(y.clamp(0, rows - 1) * cols + x.clamp(0, cols - 1)) as usize]
                };
                let around = |v: &[f32], f: fn(f32, f32) -> f32, by: f32| -> Vec<f32> {
                    (0..cols * rows)
                        .map(|k| {
                            let (x, y) = (k % cols, k / cols);
                            let mut out = 0.0;
                            for dy in -1..=1 {
                                for dx in -1..=1 {
                                    out = f(out, at(v, x + dx, y + dy));
                                }
                            }
                            out * by
                        })
                        .collect()
                };
                let grown = around(&odd, f32::max, 1.0);
                around(&grown, |a, b| a + b, 1.0 / 9.0)
            })
            .collect()
    }

    pub(super) fn merged(&self, ghosts: Option<&[Vec<f32>]>) -> Pixels {
        let cols = (self.rect.w + BLOCK - 1) / BLOCK;
        let rows = (self.rect.h + BLOCK - 1) / BLOCK;
        // Between the middles of the blocks.
        let left_out = |i: usize, x: i32, y: i32| -> f32 {
            let Some(g) = ghosts else {
                return 0.0;
            };
            let (u, v) = (
                (x as f32 + 0.5) / BLOCK as f32 - 0.5,
                (y as f32 + 0.5) / BLOCK as f32 - 0.5,
            );
            let (x0, y0) = (u.floor(), v.floor());
            let (fx, fy) = (u - x0, v - y0);
            let at = |x: f32, y: f32| {
                let (x, y) = ((x as i32).clamp(0, cols - 1), (y as i32).clamp(0, rows - 1));
                g[i][(y * cols + x) as usize]
            };
            let top = at(x0, y0) + (at(x0 + 1.0, y0) - at(x0, y0)) * fx;
            let low = at(x0, y0 + 1.0) + (at(x0 + 1.0, y0 + 1.0) - at(x0, y0 + 1.0)) * fx;
            top + (low - top) * fy
        };
        // The middle gray of the base picture stays where it is.
        let gray = srgb_to_linear(118.0 / 255.0).ln();
        let to: [f32; 3] = [0, 1, 2].map(|k| gray - self.curves[k][118] + self.light[self.base]);
        let n = self.ids.len();
        let mut out = Pixels::new(Depth::Float);
        const TALL: i32 = 64;
        for y in (0..self.rect.h).step_by(TALL as usize) {
            let part = IRect::new(0, y, self.rect.w, TALL.min(self.rect.h - y));
            let there = IRect::new(self.rect.x, self.rect.y + y, part.w, part.h);
            let seen: Vec<Vec<Px>> = self
                .ids
                .iter()
                .map(|id| self.doc.layer(*id).map(|l| l.read_canvas(there)))
                .map(Option::unwrap_or_default)
                .collect();
            let one = |k: usize| -> Px {
                let (x, y) = (k as i32 % part.w, part.y + k as i32 / part.w);
                let (mut sum, mut all) = ([0.0f32; 3], [0.0f32; 3]);
                for (i, px) in seen.iter().enumerate() {
                    let Some(p) = px.get(k).filter(|p| p[3] > 0.5) else {
                        continue;
                    };
                    let kept = 1.0 - left_out(i, x, y);
                    // One channel at an end makes the others doubtful too.
                    let least = p[..3].iter().map(|v| trust(*v)).fold(1.0, f32::min);
                    let lit = self.lit(i, p);
                    for c in 0..3 {
                        let w = (trust(p[c]) * (0.2 + 0.8 * least)).max(1e-6) * kept.max(1e-7);
                        sum[c] += w * lit[c];
                        all[c] += w;
                    }
                }
                if all[0] <= 0.0 {
                    return [0.0; 4];
                }
                // Where even the darkest is full, or the lightest empty, that
                // one is all there is to say.
                for c in 0..3 {
                    let end = |i: usize| seen[i].get(k).map(|p| p[c]);
                    if end(0).is_some_and(|v| v > 0.985) {
                        sum[c] = self.lit(0, &seen[0][k])[c] * all[c];
                    } else if end(n - 1).is_some_and(|v| v < 0.004) {
                        sum[c] = self.lit(n - 1, &seen[n - 1][k])[c] * all[c];
                    }
                }
                let v = |c: usize| linear_to_srgb((sum[c] / all[c] + to[c]).exp());
                [v(0), v(1), v(2), 1.0]
            };
            let px: Vec<Px> = (0..part.area()).into_par_iter().map(one).collect();
            out.write_rect(part, &px);
        }
        out
    }
}
