//! Three colors for every pixel from one color for each. Green is taken
//! along edges and not across them (after Hamilton and Adams); red and blue
//! follow it, with a median against colored specks.

use rayon::prelude::*;

use super::mosaic::Mosaic;

/// Green, and how far red and blue lie from it, at every pixel.
pub struct Planes {
    pub green: Vec<f32>,
    pub red: Vec<f32>,
    pub blue: Vec<f32>,
}

/// The mosaic after white balance, with its edges repeated outside.
struct Sites<'a> {
    m: &'a Mosaic,
    by: [f32; 3],
}

impl Sites<'_> {
    fn at(&self, x: i64, y: i64) -> f32 {
        // Mirrored, which keeps the pattern in step.
        let turn = |v: i64, n: i64| {
            let v = if v < 0 { -v } else { v };
            let v = if v >= n { 2 * n - 2 - v } else { v };
            v.clamp(0, n - 1) as usize
        };
        let (x, y) = (turn(x, self.m.width as i64), turn(y, self.m.height as i64));
        self.m.data[y * self.m.width + x] * self.by[self.m.color(x, y)]
    }
}

pub fn planes(m: &Mosaic, balance: [f32; 3]) -> Planes {
    let s = Sites { m, by: balance };
    let bayer = m.is_bayer();
    let (w, h) = (m.width, m.height);
    let green = rows(w, h, |x, y| {
        let here = s.at(x, y);
        if m.color(x as usize, y as usize) == 1 {
            here
        } else if bayer {
            along(&s, x, y)
        } else {
            around(&s, x, y)
        }
    });
    let side = |color: usize| {
        let known = rows(w, h, |x, y| {
            if m.color(x as usize, y as usize) == color {
                s.at(x, y) - green[y as usize * w + x as usize]
            } else {
                f32::NAN
            }
        });
        let at = |x: i64, y: i64| {
            let inside = x >= 0 && y >= 0 && x < w as i64 && y < h as i64;
            if inside {
                known[y as usize * w + x as usize]
            } else {
                f32::NAN
            }
        };
        let full = rows(w, h, |x, y| {
            let own = at(x, y);
            if !own.is_nan() {
                own
            } else if bayer {
                near(&at, x, y)
            } else {
                spread(&at, x, y)
            }
        });
        middle(&full, w, h)
    };
    let (red, blue) = rayon::join(|| side(0), || side(2));
    Planes { green, red, blue }
}

fn rows(w: usize, h: usize, f: impl Fn(i64, i64) -> f32 + Sync) -> Vec<f32> {
    let mut out = vec![0.0; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, v) in row.iter_mut().enumerate() {
            *v = f(x as i64, y as i64);
        }
    });
    out
}

/// Green at a red or blue site, from left and right or from above and below,
/// by where the picture changes less.
fn along(s: &Sites, x: i64, y: i64) -> f32 {
    let here = s.at(x, y);
    let way = |dx: i64, dy: i64| {
        let g = |k: i64| s.at(x + k * dx, y + k * dy);
        let bend = 2.0 * here - g(-2) - g(2);
        let to = (g(-1) + g(1)) / 2.0 + bend / 4.0;
        let mut change = (g(-1) - g(1)).abs() + bend.abs();
        // The rows beside this one see the same edge.
        for side in [-1, 1] {
            let q = |k: i64| s.at(x + k * dx + side * dy, y + k * dy + side * dx);
            change += (q(-1) - q(1)).abs() * 0.5 + (2.0 * q(0) - q(-2) - q(2)).abs() * 0.5;
        }
        (to, change, g(-1).min(g(1)), g(-1).max(g(1)))
    };
    let (a, ca, la, ha) = way(1, 0);
    let (b, cb, lb, hb) = way(0, 1);
    let (wa, wb) = (1.0 / (1e-4 + ca * ca), 1.0 / (1e-4 + cb * cb));
    let v = (a * wa + b * wb) / (wa + wb);
    // Not far outside what the four greens round it are.
    let (low, high) = (la.min(lb), ha.max(hb));
    let room = (high - low) * 0.5 + 0.02 * high;
    v.clamp((low - room).max(0.0), high + room)
}

/// Green in any other pattern: the greens close by, those most like each
/// other across the pixel first.
fn around(s: &Sites, x: i64, y: i64) -> f32 {
    let (mut sum, mut all) = (0.0, 0.0);
    let (w, h) = (s.m.width as i64, s.m.height as i64);
    for dy in -2..=2i64 {
        for dx in -2..=2i64 {
            let (px, py) = (x + dx, y + dy);
            if px < 0 || py < 0 || px >= w || py >= h {
                continue;
            }
            if s.m.color(px as usize, py as usize) != 1 {
                continue;
            }
            let v = s.at(px, py);
            let other = s.at(x - dx, y - dy);
            let same = s.m.color(
                (x - dx).clamp(0, w - 1) as usize,
                (y - dy).clamp(0, h - 1) as usize,
            ) == 1;
            let change = if same { (v - other).abs() } else { 0.05 };
            let k = 1.0 / ((dx * dx + dy * dy) as f32 * (0.01 + change));
            sum += v * k;
            all += k;
        }
    }
    if all > 0.0 { sum / all } else { s.at(x, y) }
}

/// A difference in a Bayer pattern: from two beside it, or four at its
/// corners.
fn near(at: &impl Fn(i64, i64) -> f32, x: i64, y: i64) -> f32 {
    let pair = |a: f32, b: f32| match (a.is_nan(), b.is_nan()) {
        (false, false) => Some(((a + b) / 2.0, (a - b).abs())),
        (false, true) => Some((a, 0.05)),
        (true, false) => Some((b, 0.05)),
        _ => None,
    };
    let beside = pair(at(x - 1, y), at(x + 1, y)).or_else(|| pair(at(x, y - 1), at(x, y + 1)));
    if let Some((v, _)) = beside {
        return v;
    }
    let a = pair(at(x - 1, y - 1), at(x + 1, y + 1));
    let b = pair(at(x + 1, y - 1), at(x - 1, y + 1));
    match (a, b) {
        (Some((a, ca)), Some((b, cb))) => {
            let (wa, wb) = (1.0 / (1e-3 + ca), 1.0 / (1e-3 + cb));
            (a * wa + b * wb) / (wa + wb)
        }
        (Some((v, _)), _) | (_, Some((v, _))) => v,
        _ => 0.0,
    }
}

fn spread(at: &impl Fn(i64, i64) -> f32, x: i64, y: i64) -> f32 {
    let (mut sum, mut all) = (0.0, 0.0);
    for dy in -3..=3i64 {
        for dx in -3..=3i64 {
            let v = at(x + dx, y + dy);
            if !v.is_nan() {
                let k = (-((dx * dx + dy * dy) as f32) / 3.0).exp();
                sum += v * k;
                all += k;
            }
        }
    }
    if all > 0.0 { sum / all } else { 0.0 }
}

/// The middle of the nine round each value.
fn middle(v: &[f32], w: usize, h: usize) -> Vec<f32> {
    if w < 3 || h < 3 {
        return v.to_vec();
    }
    rows(w, h, |x, y| {
        let mut nine = [0.0f32; 9];
        for (i, n) in nine.iter_mut().enumerate() {
            let px = (x + i as i64 % 3 - 1).clamp(0, w as i64 - 1) as usize;
            let py = (y + i as i64 / 3 - 1).clamp(0, h as i64 - 1) as usize;
            *n = v[py * w + px];
        }
        *nine.select_nth_unstable_by(4, f32::total_cmp).1
    })
}
