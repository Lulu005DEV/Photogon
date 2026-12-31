//! PatchMatch: for each patch that touches the hole, find the most similar
//! patch made only of known pixels (Barnes et al., 2009).

use super::grid::Grid;
use crate::paint::rng::Rng;

/// Where each patch centre looks for its match; `NONE` where it has not.
pub(super) type Field = Vec<[u16; 2]>;
pub(super) const NONE: [u16; 2] = [u16::MAX; 2];

pub(super) struct Matcher<'a> {
    pub g: &'a Grid,
    pub r: usize,
    /// Running totals of hole pixels, so any patch is counted in four reads,
    /// and of pixels that may not be copied.
    holes: Vec<u32>,
    barred: Vec<u32>,
    /// Centres whose whole patch is known.
    pub sources: Vec<[u16; 2]>,
    /// Centres whose patch touches the hole.
    pub targets: Vec<[u16; 2]>,
    /// How far each pixel is from the nearest known one.
    pub(super) depth: &'a [f32],
}

impl<'a> Matcher<'a> {
    pub fn new(g: &'a Grid, r: usize, depth: &'a [f32]) -> Self {
        let stride = g.w + 1;
        let totals = |of: &[bool]| {
            let mut out = vec![0u32; stride * (g.h + 1)];
            for y in 0..g.h {
                for x in 0..g.w {
                    out[(y + 1) * stride + x + 1] = u32::from(of[y * g.w + x])
                        + out[y * stride + x + 1]
                        + out[(y + 1) * stride + x]
                        - out[y * stride + x];
                }
            }
            out
        };
        let holes = totals(&g.hole);
        let barred = if g.barred.is_empty() {
            Vec::new()
        } else {
            totals(&g.barred)
        };
        let mut m = Self {
            g,
            r,
            holes,
            barred,
            sources: vec![],
            targets: vec![],
            depth,
        };
        let (xs, ys) = (g.w.saturating_sub(2 * r), g.h.saturating_sub(2 * r));
        for y in (0..ys).map(|v| v + r) {
            for x in (0..xs).map(|v| v + r) {
                let c = [x as u16, y as u16];
                if m.in_patch(&m.holes, x, y) == 0 {
                    if m.may_copy(x, y) {
                        m.sources.push(c);
                    }
                } else {
                    m.targets.push(c);
                }
            }
        }
        m
    }

    fn in_patch(&self, of: &[u32], x: usize, y: usize) -> u32 {
        let (s, r) = (self.g.w + 1, self.r);
        let (x0, y0, x1, y1) = (x - r, y - r, x + r + 1, y + r + 1);
        of[y1 * s + x1] + of[y0 * s + x0] - of[y0 * s + x1] - of[y1 * s + x0]
    }

    /// No pixel of the patch is kept from being copied.
    fn may_copy(&self, x: usize, y: usize) -> bool {
        self.barred.is_empty() || self.in_patch(&self.barred, x, y) == 0
    }

    pub(super) fn usable(&self, x: i64, y: i64) -> bool {
        let (r, g) = (self.r as i64, self.g);
        x >= r
            && y >= r
            && x + r < g.w as i64
            && y + r < g.h as i64
            && self.in_patch(&self.holes, x as usize, y as usize) == 0
            && self.may_copy(x as usize, y as usize)
    }

    /// Squared colour distance of the patches at `a` and `b`, or more than
    /// `limit` as soon as it is clear that it is.
    pub(super) fn dist(&self, a: [u16; 2], b: [u16; 2], limit: f32) -> f32 {
        let (g, r) = (self.g, self.r);
        let mut total = 0.0;
        for dy in 0..=2 * r {
            let ra = (a[1] as usize + dy - r) * g.w + a[0] as usize - r;
            let rb = (b[1] as usize + dy - r) * g.w + b[0] as usize - r;
            for dx in 0..=2 * r {
                total += g.unlike(ra + dx, rb + dx);
            }
            if total > limit {
                return total;
            }
        }
        total
    }

    pub fn random_field(&self, rng: &mut Rng) -> Option<Field> {
        if self.sources.is_empty() {
            return None;
        }
        let pick = |rng: &mut Rng| {
            self.sources[(rng.unit() * self.sources.len() as f32) as usize % self.sources.len()]
        };
        let mut field = vec![NONE; self.g.w * self.g.h];
        for t in &self.targets {
            field[t[1] as usize * self.g.w + t[0] as usize] = pick(rng);
        }
        Some(field)
    }

    /// Matches for the targets that `field` has none for.
    pub fn completed(&self, mut field: Field, rng: &mut Rng) -> Option<Field> {
        let any = self.random_field(rng)?;
        for (f, a) in field.iter_mut().zip(any) {
            if *f == NONE {
                *f = a;
            }
        }
        Some(field)
    }

    /// Carries matches from a field made at half the size.
    pub fn lift(&self, coarse: &Field, coarse_w: usize, rng: &mut Rng) -> Option<Field> {
        let mut field = self.random_field(rng)?;
        for t in &self.targets {
            let (x, y) = (t[0] as usize, t[1] as usize);
            let from = coarse
                .get((y / 2) * coarse_w + x / 2)
                .copied()
                .unwrap_or(NONE);
            if from == NONE {
                continue;
            }
            let (sx, sy) = (
                2 * i64::from(from[0]) + (x % 2) as i64,
                2 * i64::from(from[1]) + (y % 2) as i64,
            );
            if self.usable(sx, sy) {
                field[y * self.g.w + x] = [sx as u16, sy as u16];
            }
        }
        Some(field)
    }

    /// One sweep of propagation and random search, up to `far` pixels from the
    /// match so far, over every target.
    pub fn sweep(&self, field: &mut Field, rng: &mut Rng, forward: bool, far: f32) {
        let w = self.g.w;
        let order: Box<dyn Iterator<Item = &[u16; 2]>> = if forward {
            Box::new(self.targets.iter())
        } else {
            Box::new(self.targets.iter().rev())
        };
        let step: i64 = if forward { 1 } else { -1 };
        for t in order {
            let (x, y) = (i64::from(t[0]), i64::from(t[1]));
            let at = (y as usize) * w + x as usize;
            let mut best = field[at];
            let mut best_d = self.dist(*t, best, f32::MAX);
            let try_it = |c: [i64; 2], best: &mut [u16; 2], best_d: &mut f32| {
                if self.usable(c[0], c[1]) {
                    let c = [c[0] as u16, c[1] as u16];
                    let d = self.dist(*t, c, *best_d);
                    if d < *best_d {
                        (*best, *best_d) = (c, d);
                    }
                }
            };
            for (nx, ny) in [(x - step, y), (x, y - step)] {
                if nx < 0 || ny < 0 || nx as usize >= w || ny as usize >= self.g.h {
                    continue;
                }
                let n = field[ny as usize * w + nx as usize];
                if n != NONE {
                    try_it(
                        [i64::from(n[0]) + (x - nx), i64::from(n[1]) + (y - ny)],
                        &mut best,
                        &mut best_d,
                    );
                }
            }
            let mut reach = far.min(w.max(self.g.h) as f32);
            while reach >= 1.0 {
                let c = [
                    i64::from(best[0]) + (rng.signed() * reach) as i64,
                    i64::from(best[1]) + (rng.signed() * reach) as i64,
                ];
                try_it(c, &mut best, &mut best_d);
                reach /= 2.0;
            }
            field[at] = best;
        }
    }
}
