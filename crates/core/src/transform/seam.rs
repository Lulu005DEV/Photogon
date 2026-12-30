//! Content-Aware Scale by seam carving (Avidan and Shamir, 2007): to make a
//! picture narrower, the least interesting path of pixels from top to bottom
//! is removed, again and again; to widen it, such paths are doubled.

use rayon::prelude::*;

use super::planes::{premultiply, unpremultiply};
use crate::depth::Px;

/// A picture being carved: premultiplied pixels, and which of them may not
/// be touched.
#[derive(Clone)]
struct Carve {
    w: usize,
    h: usize,
    px: Vec<Px>,
    keep: Vec<bool>,
}

/// How much a pixel stands out from what lies beside and above it.
fn brightness(p: Px) -> f32 {
    0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2] + 0.5 * p[3]
}

/// Added to the cost of a protected pixel: more than any seam of ordinary
/// pixels can cost, so those are used up first.
const PROTECTED: f32 = 1.0e5;

impl Carve {
    fn at(&self, x: usize, y: usize) -> f32 {
        brightness(self.px[y * self.w + x])
    }

    fn energy(&self) -> Vec<f32> {
        let (w, h) = (self.w, self.h);
        let mut out = vec![0.0f32; w * h];
        out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let (up, down) = (y.saturating_sub(1), (y + 1).min(h - 1));
            for (x, e) in row.iter_mut().enumerate() {
                let (left, right) = (x.saturating_sub(1), (x + 1).min(w - 1));
                *e = (self.at(left, y) - self.at(right, y)).abs()
                    + (self.at(x, up) - self.at(x, down)).abs()
                    + if self.keep[y * w + x] { PROTECTED } else { 0.0 };
            }
        });
        out
    }

    /// The cheapest seam: the column to remove in each row.
    fn seam(&self) -> Vec<usize> {
        let (w, h) = (self.w, self.h);
        let mut cost = self.energy();
        let mut from = vec![0i8; w * h];
        for y in 1..h {
            for x in 0..w {
                let lo = x.saturating_sub(1);
                let hi = (x + 1).min(w - 1);
                let (mut best, mut at) = (cost[(y - 1) * w + x], 0i8);
                if cost[(y - 1) * w + lo] < best {
                    (best, at) = (cost[(y - 1) * w + lo], -1);
                }
                if cost[(y - 1) * w + hi] < best {
                    (best, at) = (cost[(y - 1) * w + hi], 1);
                }
                cost[y * w + x] += best;
                from[y * w + x] = at;
            }
        }
        let last = &cost[(h - 1) * w..];
        let mut x = (0..w)
            .min_by(|&a, &b| last[a].total_cmp(&last[b]))
            .unwrap_or(0);
        let mut seam = vec![0; h];
        for y in (0..h).rev() {
            seam[y] = x;
            x = (x as i64 + i64::from(from[y * w + x])).clamp(0, w as i64 - 1) as usize;
        }
        seam
    }

    fn remove(&mut self, seam: &[usize]) {
        let w = self.w;
        let mut px = Vec::with_capacity((w - 1) * self.h);
        let mut keep = Vec::with_capacity((w - 1) * self.h);
        for (y, &cut) in seam.iter().enumerate() {
            let row = y * w;
            px.extend_from_slice(&self.px[row..row + cut]);
            px.extend_from_slice(&self.px[row + cut + 1..row + w]);
            keep.extend_from_slice(&self.keep[row..row + cut]);
            keep.extend_from_slice(&self.keep[row + cut + 1..row + w]);
        }
        (self.px, self.keep, self.w) = (px, keep, w - 1);
    }

    fn transposed(&self) -> Self {
        let (w, h) = (self.w, self.h);
        let mut px = Vec::with_capacity(w * h);
        let mut keep = Vec::with_capacity(w * h);
        for x in 0..w {
            for y in 0..h {
                px.push(self.px[y * w + x]);
                keep.push(self.keep[y * w + x]);
            }
        }
        Self {
            w: h,
            h: w,
            px,
            keep,
        }
    }

    fn narrower(&mut self, by: usize) {
        for _ in 0..by {
            if self.w < 2 {
                break;
            }
            let seam = self.seam();
            self.remove(&seam);
        }
    }

    /// Doubles the `by` cheapest seams (found one after another, as if they
    /// were being removed), by putting the average of a seam pixel and the
    /// one beside it next to it.
    fn wider(&mut self, by: usize) {
        let (w, h) = (self.w, self.h);
        let mut probe = self.clone();
        // The original column of each pixel still in the probe.
        let mut origin: Vec<usize> = (0..h).flat_map(|_| 0..w).collect();
        let mut doubled = vec![Vec::new(); h];
        for _ in 0..by {
            if probe.w < 2 {
                break;
            }
            let seam = probe.seam();
            for (y, &x) in seam.iter().enumerate() {
                doubled[y].push(origin[y * probe.w + x]);
            }
            let mut left = Vec::with_capacity((probe.w - 1) * h);
            for (y, &cut) in seam.iter().enumerate() {
                let row = y * probe.w;
                left.extend_from_slice(&origin[row..row + cut]);
                left.extend_from_slice(&origin[row + cut + 1..row + probe.w]);
            }
            origin = left;
            probe.remove(&seam);
        }
        let mut px = Vec::new();
        let mut keep = Vec::new();
        let mut width = 0;
        for (y, cols) in doubled.iter().enumerate() {
            let before = px.len();
            for x in 0..w {
                let p = self.px[y * w + x];
                px.push(p);
                keep.push(self.keep[y * w + x]);
                if cols.contains(&x) {
                    let n = self.px[y * w + (x + 1).min(w - 1)];
                    px.push(std::array::from_fn(|i| (p[i] + n[i]) / 2.0));
                    keep.push(self.keep[y * w + x]);
                }
            }
            width = px.len() - before;
        }
        (self.px, self.keep, self.w) = (px, keep, width);
    }

    fn resize_width(&mut self, to: usize) {
        // Each round changes the width; the count only guards against a bug.
        for _ in 0..to.max(self.w) + 4 {
            if self.w == to {
                break;
            }
            // Widening in steps of at most half keeps enough seams to find.
            if to > self.w {
                self.wider((to - self.w).min(self.w / 2).max(1));
            } else {
                self.narrower(self.w - to);
            }
        }
    }
}

/// The picture (straight alpha, `w` × `h`) at a new size, with the parts
/// that matter least squeezed or stretched most. `protect` marks pixels to
/// leave alone. None if a size is zero or the result would be absurdly big.
pub fn seam_resize(
    pixels: &[Px],
    w: usize,
    h: usize,
    protect: Option<&[bool]>,
    new_w: usize,
    new_h: usize,
) -> Option<Vec<Px>> {
    let ok = w >= 2 && h >= 2 && pixels.len() == w * h && new_w >= 2 && new_h >= 2;
    if !ok || new_w.saturating_mul(new_h) > 100_000_000 {
        return None;
    }
    let mut c = Carve {
        w,
        h,
        px: pixels.iter().map(|&p| premultiply(p)).collect(),
        keep: protect.map_or_else(|| vec![false; w * h], <[bool]>::to_vec),
    };
    c.resize_width(new_w);
    if new_h != h {
        let mut t = c.transposed();
        t.resize_width(new_h);
        c = t.transposed();
    }
    Some(c.px.into_iter().map(unpremultiply).collect())
}
