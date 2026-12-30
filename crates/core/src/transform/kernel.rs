//! Scaling along the sides of the picture, one direction after the other,
//! with the kernels Image Size offers. When a picture gets smaller the
//! kernel widens, so every source pixel counts.

use kurbo::Affine;
use rayon::prelude::*;

use super::resample::mapped_rect;
use crate::geom::IRect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kernel {
    Bilinear,
    Bicubic,
    /// Softer, for enlarging.
    Smoother,
    /// Crisper, for reducing.
    Sharper,
}

/// The cubic of Keys, by how far it goes below zero.
fn cubic(x: f64, a: f64) -> f64 {
    let x = x.abs();
    if x < 1.0 {
        ((a + 2.0) * x - (a + 3.0)) * x * x + 1.0
    } else if x < 2.0 {
        (((x - 5.0) * x + 8.0) * x - 4.0) * a
    } else {
        0.0
    }
}

/// A kernel for one scale. The numbers are those two people measured on
/// Photoshop, on CS5.1 and on 25.4 (see `crates/compare/RESEARCH.md`).
struct Shape {
    /// The cubic's number; without one the kernel is a triangle, or a plain
    /// average if `flat`.
    a: Option<f64>,
    flat: bool,
    /// How far it reaches to each side, in pixels of the source.
    wide: f64,
}

impl Shape {
    fn new(kernel: Kernel, scale: f64) -> Self {
        let (reduced, small) = ((1.0 / scale).max(1.0), scale.min(1.0));
        let cubic = |a: f64, more: f64| Self {
            a: Some(a),
            flat: false,
            wide: reduced * more,
        };
        match kernel {
            Kernel::Bilinear => Self {
                a: None,
                flat: scale < 0.5,
                wide: reduced,
            },
            Kernel::Bicubic => cubic(-0.75, 1.0),
            Kernel::Smoother if scale >= 1.0 => cubic(-0.625, 1.15),
            Kernel::Smoother => cubic(0.5 * small - 1.125, 1.15),
            Kernel::Sharper if scale >= 1.0 => cubic(-1.0, 1.05),
            Kernel::Sharper => cubic(1.6 * small - 2.6, 1.05),
        }
    }

    fn reach(&self) -> f64 {
        match self.a {
            Some(_) => 2.0 * self.wide,
            None if self.flat => (self.wide + 1.0) / 2.0,
            None => self.wide,
        }
    }

    /// The weight of a pixel this far away, in pixels of the source.
    fn weight(&self, far: f64) -> f64 {
        match self.a {
            Some(a) => cubic(far / self.wide, a),
            // How much of the pixel the new one covers.
            None if self.flat => {
                let (low, high) = (far - 0.5, far + 0.5);
                (high.min(self.wide / 2.0) - low.max(-self.wide / 2.0)).clamp(0.0, 1.0)
            }
            None => (1.0 - (far / self.wide).abs()).max(0.0),
        }
    }
}

/// Which source pixels make one destination pixel.
struct Pull {
    first: i32,
    weights: Vec<f32>,
    /// How much of the pixel lies inside the source at all.
    cover: f32,
}

/// The pulls for `count` pixels from `start`, where a source pixel `u` lands
/// at `u * scale + shift` and the source has `n` pixels.
fn pulls(kernel: Kernel, start: i32, count: i32, scale: f64, shift: f64, n: i32) -> Vec<Pull> {
    let shape = Shape::new(kernel, scale);
    let reach = shape.reach();
    let (left, right) = (shift, shift + f64::from(n) * scale);
    (start..start + count)
        .map(|d| {
            let d = f64::from(d);
            let middle = (d + 0.5 - shift) / scale - 0.5;
            let first = (middle - reach).ceil() as i32;
            let last = (middle + reach).floor() as i32;
            let raw: Vec<f64> = (first..=last)
                .map(|s| shape.weight(f64::from(s) - middle))
                .collect();
            let sum: f64 = raw.iter().sum();
            let sum = if sum.abs() < 1e-9 { 1.0 } else { sum };
            let inside = (d + 1.0).min(right) - d.max(left);
            Pull {
                first,
                weights: raw.iter().map(|w| (w / sum) as f32).collect(),
                cover: if inside > 1.0 - 1e-6 {
                    1.0
                } else {
                    inside.max(0.0) as f32
                },
            }
        })
        .collect()
}

/// The scale and shift of a map that neither turns, leans nor flips.
pub(super) fn upright(map: Affine) -> Option<[f64; 4]> {
    let [a, b, c, d, e, f] = map.as_coeffs();
    (b.abs() < 1e-12 && c.abs() < 1e-12 && a > 0.0 && d > 0.0).then_some([a, d, e, f])
}

/// Averages whole blocks of pixels, so that what is left is nearer to its new
/// size. The blocks begin at the corner of `from`.
fn blocks<const N: usize>(
    src: &[[f32; N]],
    from: IRect,
    (bx, by): (i32, i32),
) -> (IRect, Vec<[f32; N]>) {
    let up = |n: i32, b: i32| (n + b - 1) / b;
    let to = IRect::new(0, 0, up(from.w, bx), up(from.h, by));
    let mut out = vec![[0.0f32; N]; to.area()];
    out.par_chunks_mut(to.w as usize)
        .enumerate()
        .for_each(|(y, line)| {
            for (x, slot) in line.iter_mut().enumerate() {
                let mut sum = [0.0f32; N];
                for j in 0..by {
                    let row = (y as i32 * by + j).min(from.h - 1) as usize * from.w as usize;
                    for i in 0..bx {
                        let p = src[row + (x as i32 * bx + i).min(from.w - 1) as usize];
                        sum.iter_mut().zip(p).for_each(|(s, v)| *s += v);
                    }
                }
                *slot = sum.map(|v| v / (bx * by) as f32);
            }
        });
    (to, out)
}

/// `src` covers `from`; edge pixels are repeated outwards for the kernel.
/// Below a quarter of the size, blocks are averaged first, down to four times
/// what is asked for.
pub(super) fn scale<const N: usize>(
    src: &[[f32; N]],
    from: IRect,
    map: Affine,
    kernel: Kernel,
) -> (IRect, Vec<[f32; N]>) {
    let Some([sx, sy, e, f]) = upright(map) else {
        return (IRect::EMPTY, Vec::new());
    };
    let to = mapped_rect(from, map);
    let block = |s: f64| ((0.25 / s + 1e-9).floor() as i32).max(1);
    let (bx, by) = (block(sx), block(sy));
    let corner = [
        e + f64::from(from.x) * sx,
        f + f64::from(from.y) * sy,
        sx * f64::from(bx),
        sy * f64::from(by),
    ];
    // Bilinear averages everything by itself then.
    if (bx, by) == (1, 1) || kernel == Kernel::Bilinear {
        return pull(src, from, [corner[0], corner[1], sx, sy], kernel, to);
    }
    let (small, data) = blocks(src, from, (bx, by));
    pull(&data, small, corner, kernel, to)
}

/// Makes the pixels of `to`, where the corner of `src` lands at `x`, `y`.
fn pull<const N: usize>(
    src: &[[f32; N]],
    from: IRect,
    [x, y, sx, sy]: [f64; 4],
    kernel: Kernel,
    to: IRect,
) -> (IRect, Vec<[f32; N]>) {
    let across = pulls(kernel, to.x, to.w, sx, x, from.w);
    let down = pulls(kernel, to.y, to.h, sy, y, from.h);
    let width = from.w as usize;
    // Photoshop keeps the values within the range of the picture between the
    // two directions, and at the end.
    let ends = |all: &[f32; N]| {
        all.iter()
            .fold((0.0f32, 1.0f32), |(a, b), v| (a.min(*v), b.max(*v)))
    };
    let range = src
        .par_iter()
        .map(ends)
        .reduce(|| (0.0, 1.0), |a, b| (a.0.min(b.0), a.1.max(b.1)));
    let kept = |v: f32| v.clamp(range.0, range.1);
    let mut half = vec![[0.0f32; N]; to.w as usize * from.h as usize];
    half.par_chunks_mut(to.w as usize)
        .enumerate()
        .for_each(|(y, line)| {
            let row = &src[y * width..(y + 1) * width];
            for (slot, p) in line.iter_mut().zip(&across) {
                let mut sum = [0.0f32; N];
                for (i, w) in p.weights.iter().enumerate() {
                    let x = (p.first + i as i32).clamp(0, from.w - 1) as usize;
                    sum.iter_mut().zip(row[x]).for_each(|(s, v)| *s += v * w);
                }
                *slot = sum.map(|v| kept(v) * p.cover);
            }
        });
    let mut out = vec![[0.0f32; N]; to.area()];
    out.par_chunks_mut(to.w as usize)
        .zip(&down)
        .for_each(|(line, p)| {
            for (i, w) in p.weights.iter().enumerate() {
                let y = (p.first + i as i32).clamp(0, from.h - 1) as usize;
                let row = &half[y * to.w as usize..(y + 1) * to.w as usize];
                for (slot, v) in line.iter_mut().zip(row) {
                    slot.iter_mut().zip(v).for_each(|(s, v)| *s += v * w);
                }
            }
            for slot in line.iter_mut() {
                *slot = slot.map(|v| kept(v) * p.cover);
            }
        });
    (to, out)
}

#[cfg(test)]
#[path = "kernel_tests.rs"]
mod tests;
