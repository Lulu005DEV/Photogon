//! The light of the source at the places of a part, and how much of each mask
//! there is.

use rayon::prelude::*;

use super::knobs::Knobs;
use super::plan::Plan;
use super::space::{smooth, times};
use crate::depth::Px;
use crate::geom::IRect;

/// How much of each mask there is at each pixel.
pub(super) type Weights = Vec<Vec<f32>>;

impl Plan {
    /// The source's light at each pixel, balanced and exposed, and how much of
    /// each mask is there.
    pub(super) fn sample(&self, rect: IRect, scale: f32) -> (Vec<Px>, Weights) {
        let (level, own) = self.source.level(scale);
        let (w, h) = (rect.w as usize, rect.h as usize);
        let warp = self.warp();
        let o = &self.settings.optics;
        let (cx, cy) = (warp.from.0 / 2.0, warp.from.1 / 2.0);
        let far = cx * cx + cy * cy;
        let begin = o.midpoint / 100.0 * 0.6;
        let rows: Vec<(Vec<Px>, Vec<f32>)> = (0..h)
            .into_par_iter()
            .map(|j| {
                let mut row = Vec::with_capacity(w);
                let mut weights = Vec::with_capacity(w * self.masks.len());
                for i in 0..w {
                    let x = ((rect.x + i as i32) as f32 + 0.5) / scale;
                    let y = ((rect.y + j as i32) as f32 + 0.5) / scale;
                    let (u, v) = warp.source(x, y);
                    let at = |k: f32| {
                        let (u, v) = (cx + (u - cx) * k, cy + (v - cy) * k);
                        level.between(u * own - 0.5, v * own - 0.5)
                    };
                    let mut p = at(1.0);
                    if o.fringe != [0.0; 2] {
                        p[0] = at(1.0 + o.fringe[0] / 100.0 * 0.004)[0];
                        p[2] = at(1.0 + o.fringe[1] / 100.0 * 0.004)[2];
                    }
                    let a = p[3].min(1.0);
                    if a > 0.0 {
                        (0..3).for_each(|k| p[k] /= a);
                    }
                    p[3] = a;
                    if o.vignette != 0.0 {
                        let r = (((u - cx).powi(2) + (v - cy).powi(2)) / far).sqrt();
                        let by = o.vignette / 100.0 * 1.2 * smooth(begin, 1.15, r);
                        (0..3).for_each(|k| p[k] *= (1.0 + by).max(0.0));
                    }
                    if !self.masks.is_empty() {
                        let shown = self.first([p[0], p[1], p[2]]);
                        let place = [u / warp.from.0, v / warp.from.1];
                        weights.extend(self.masks.iter().map(|m| m.0.at(place, shown)));
                    }
                    let c = times(&self.white, [p[0], p[1], p[2]]).map(|v| v.max(0.0));
                    row.push([c[0], c[1], c[2], p[3]]);
                }
                (row, weights)
            })
            .collect();
        let n = self.masks.len();
        let mut px = Vec::with_capacity(w * h);
        let mut weights: Weights = vec![Vec::with_capacity(w * h); n];
        for (row, own) in rows {
            px.extend(row);
            for (k, all) in weights.iter_mut().enumerate() {
                all.extend(own.iter().skip(k).step_by(n.max(1)));
            }
        }
        (px, weights)
    }

    /// The sliders at pixel `i`, with the masks' added.
    pub(super) fn knobs(&self, weights: &Weights, i: usize) -> Knobs {
        let mut k = self.settings.knobs;
        for (own, m) in weights.iter().zip(&self.masks) {
            if own[i] > 0.0 {
                k.add(&m.1, own[i]);
            }
        }
        k
    }

    /// What the masks add to knob `at` for each pixel.
    pub(super) fn added(&self, weights: &Weights, at: usize) -> Option<Vec<f32>> {
        let on = self.masks.iter().any(|m| m.1.0[at] != 0.0);
        let one = |i: usize| {
            let all = weights.iter().zip(&self.masks);
            all.map(|(w, m)| w[i] * m.1.0[at]).sum::<f32>()
        };
        on.then(|| (0..weights[0].len()).into_par_iter().map(one).collect())
    }
}
