//! What the pixels of the hole become, by the patches that cover them.

use super::busy::Busy;
use super::grid::P;
use super::matcher::*;
use rayon::prelude::*;

/// How much less a patch counts for each pixel its middle lies deeper in the
/// hole: what is near the edge is surer.
pub(super) const FALLS: f32 = 0.93;

impl<'a> Matcher<'a> {
    /// How much each target's patch is to be trusted: more near the edge of
    /// the hole, and more the better its match is.
    pub(super) fn trust(&self, field: &Field) -> Vec<f32> {
        let at = |t: &[u16; 2]| t[1] as usize * self.g.w + t[0] as usize;
        let apart: Vec<f32> = self
            .targets
            .par_iter()
            .map(|t| match field[at(t)] {
                NONE => f32::MAX,
                s => self.dist(*t, s, f32::MAX),
            })
            .collect();
        let mut order: Vec<f32> = apart.iter().copied().filter(|d| *d < f32::MAX).collect();
        order.sort_by(f32::total_cmp);
        let usual = order.get(order.len() * 3 / 4).copied().unwrap_or(1.0);
        let spread = (2.0 * usual).max(1e-6);
        self.targets
            .iter()
            .zip(apart)
            .map(|(t, d)| {
                let near = FALLS.powf(self.depth[at(t)]);
                near * (-d / spread).exp().max(1e-6)
            })
            .collect()
    }

    /// New values for the hole: each pixel is the mean of what every patch
    /// covering it says it should be, by how much each is trusted.
    pub fn vote(&self, field: &Field) -> Vec<(usize, P, Busy)> {
        let trust = self.trust(field);
        let (w, r) = (self.g.w, self.r);
        let mut sum = vec![[0.0f32; 7]; w * self.g.h];
        for (t, much) in self.targets.iter().zip(trust) {
            let s = field[t[1] as usize * w + t[0] as usize];
            if s == NONE {
                continue;
            }
            for dy in 0..=2 * r {
                for dx in 0..=2 * r {
                    let to = (t[1] as usize + dy - r) * w + t[0] as usize + dx - r;
                    if !self.g.hole[to] {
                        continue;
                    }
                    let at = (s[1] as usize + dy - r) * w + s[0] as usize + dx - r;
                    let (from, busy) = (self.g.px[at], self.g.busy[at]);
                    for k in 0..4 {
                        sum[to][k] += from[k] * much;
                    }
                    sum[to][4] += much;
                    sum[to][5] += busy[0] * much;
                    sum[to][6] += busy[1] * much;
                }
            }
        }
        (0..w * self.g.h)
            .filter(|&i| sum[i][4] > 0.0)
            .map(|i| {
                let mean = |k: usize| sum[i][k] / sum[i][4];
                (i, [0, 1, 2, 3].map(mean), [5, 6].map(mean))
            })
            .collect()
    }
}
