//! Points that can be found again in another picture: corners at several
//! sizes, each with a description of what is around it that does not change
//! when the picture is turned or made lighter.

use std::f32::consts::TAU;

use rayon::prelude::*;

use super::small::soften;

/// One brightness picture, 0 to 1. Empty places hold a value below 0.
#[derive(Clone)]
pub(super) struct Gray {
    pub w: usize,
    pub h: usize,
    pub data: Vec<f32>,
}

pub(super) struct Corner {
    /// In pixels of the picture `find` was given.
    pub at: (f32, f32),
    pub bits: [u64; 4],
}

/// Corners kept for each picture.
const MOST: usize = 1800;
/// Each size is this much smaller than the last.
const STEP: f32 = 1.3;
/// Room around a corner that its description needs.
const EDGE: usize = 18;

impl Gray {
    pub(super) fn at(&self, x: isize, y: isize) -> f32 {
        self.data[y as usize * self.w + x as usize]
    }

    fn smaller(&self, by: f32) -> Self {
        let (w, h) = ((self.w as f32 / by) as usize, (self.h as f32 / by) as usize);
        let mut soft = self.data.clone();
        if by > 1.6 {
            soften(&mut soft, self.w, self.h, (by / 2.0) as usize);
        }
        let mut data = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = ((x as f32 + 0.5) * by - 0.5, (y as f32 + 0.5) * by - 0.5);
                let x0 = (fx.max(0.0) as usize).min(self.w - 1);
                let y0 = (fy.max(0.0) as usize).min(self.h - 1);
                let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
                let (tx, ty) = (
                    (fx - x0 as f32).clamp(0.0, 1.0),
                    (fy - y0 as f32).clamp(0.0, 1.0),
                );
                let g = |x: usize, y: usize| soft[y * self.w + x];
                let top = g(x0, y0) * (1.0 - tx) + g(x1, y0) * tx;
                let low = g(x0, y1) * (1.0 - tx) + g(x1, y1) * tx;
                data.push(top * (1.0 - ty) + low * ty);
            }
        }
        Self { w, h, data }
    }
}

/// The 16 pixels on a circle of radius 3.
const CIRCLE: [(isize, isize); 16] = [
    (0, -3),
    (1, -3),
    (2, -2),
    (3, -1),
    (3, 0),
    (3, 1),
    (2, 2),
    (1, 3),
    (0, 3),
    (-1, 3),
    (-2, 2),
    (-3, 1),
    (-3, 0),
    (-3, -1),
    (-2, -2),
    (-1, -3),
];

/// Nine pixels in a row on the circle are all lighter or all darker.
fn is_corner(g: &Gray, x: isize, y: isize, step: f32) -> bool {
    let middle = g.at(x, y);
    let (mut light, mut dark) = (0u32, 0u32);
    for (i, (dx, dy)) in CIRCLE.iter().enumerate() {
        let v = g.at(x + dx, y + dy);
        light |= u32::from(v > middle + step) << i;
        dark |= u32::from(v < middle - step) << i;
    }
    let run = |bits: u32| {
        let mut left = bits | bits << 16;
        for _ in 0..8 {
            left &= left >> 1;
        }
        left != 0
    };
    (light != 0 && run(light)) || (dark != 0 && run(dark))
}

/// How much the picture changes in both directions around a point (Harris).
fn strength(g: &Gray, x: isize, y: isize) -> f32 {
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
    for j in y - 3..=y + 3 {
        for i in x - 3..=x + 3 {
            let dx = g.at(i + 1, j) - g.at(i - 1, j);
            let dy = g.at(i, j + 1) - g.at(i, j - 1);
            (xx, yy, xy) = (xx + dx * dx, yy + dy * dy, xy + dx * dy);
        }
    }
    xx * yy - xy * xy - 0.04 * (xx + yy) * (xx + yy)
}

/// Pairs of places to compare, in a round patch of radius 12.
fn pattern() -> Vec<[(f32, f32); 2]> {
    let mut seed = 0x9E37_79B9u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    let mut place = || {
        let (r, a) = (12.0 * next().powf(0.7), next() * TAU);
        (r * a.cos(), r * a.sin())
    };
    (0..256).map(|_| [place(), place()]).collect()
}

/// The direction from the middle of the patch to its light side.
fn facing(g: &Gray, x: isize, y: isize) -> f32 {
    let (mut mx, mut my) = (0.0, 0.0);
    for j in -10isize..=10 {
        for i in -10isize..=10 {
            if i * i + j * j <= 100 {
                let v = g.at(x + i, y + j);
                (mx, my) = (mx + v * i as f32, my + v * j as f32);
            }
        }
    }
    my.atan2(mx)
}

/// The corners of one size, the strongest `most`, spread over the picture.
fn at_size(g: &Gray, by: f32, most: usize, pairs: &[[(f32, f32); 2]]) -> Vec<Corner> {
    if g.w <= EDGE * 2 + 2 || g.h <= EDGE * 2 + 2 {
        return Vec::new();
    }
    let mut soft = g.data.clone();
    soften(&mut soft, g.w, g.h, 1);
    let soft = Gray { data: soft, ..*g };
    let mut found: Vec<(f32, usize, usize)> = (EDGE..g.h - EDGE)
        .into_par_iter()
        .flat_map_iter(|y| {
            let soft = &soft;
            (EDGE..g.w - EDGE).filter_map(move |x| {
                let (ix, iy) = (x as isize, y as isize);
                let found = is_corner(soft, ix, iy, 0.018);
                found.then(|| (strength(soft, ix, iy), x, y))
            })
        })
        .filter(|c| c.0 > 0.0)
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    // The strongest in each small square, so that no place takes them all.
    let side = 6;
    let across = g.w / side + 1;
    let mut taken = vec![false; across * (g.h / side + 1)];
    let block = 80;
    let wide = g.w / block + 1;
    let blocks = wide * (g.h / block + 1);
    let share = (most * 3 / blocks).max(6);
    let mut used = vec![0usize; blocks];
    found.retain(|&(_, x, y)| {
        let cell = &mut taken[y / side * across + x / side];
        let count = &mut used[y / block * wide + x / block];
        let keep = !*cell && *count < share;
        if keep {
            *cell = true;
            *count += 1;
        }
        keep
    });
    found.truncate(most);
    found
        .into_par_iter()
        .map(|(_, x, y)| describe(&soft, x, y, by, pairs))
        .collect()
}

fn describe(g: &Gray, x: usize, y: usize, by: f32, pairs: &[[(f32, f32); 2]]) -> Corner {
    let (ix, iy) = (x as isize, y as isize);
    let (sin, cos) = facing(g, ix, iy).sin_cos();
    let look = |(px, py): (f32, f32)| {
        let (dx, dy) = (px * cos - py * sin, px * sin + py * cos);
        g.at(ix + dx.round() as isize, iy + dy.round() as isize)
    };
    let mut bits = [0u64; 4];
    for (n, [a, b]) in pairs.iter().enumerate() {
        bits[n / 64] |= u64::from(look(*a) < look(*b)) << (n % 64);
    }
    Corner {
        at: ((x as f32 + 0.5) * by, (y as f32 + 0.5) * by),
        bits,
    }
}

/// Corners of `g` at five sizes.
pub(super) fn find(g: &Gray) -> Vec<Corner> {
    let pairs = pattern();
    let sizes: Vec<f32> = (0..5).map(|n| STEP.powi(n)).collect();
    let all: f32 = sizes.iter().map(|s| 1.0 / (s * s)).sum();
    sizes
        .iter()
        .flat_map(|&by| {
            let most = (MOST as f32 / (by * by) / all) as usize;
            if by == 1.0 {
                at_size(g, by, most, &pairs)
            } else {
                at_size(&g.smaller(by), by, most, &pairs)
            }
        })
        .collect()
}
