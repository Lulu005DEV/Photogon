//! A gradient's colors worked out once, for fast lookups.

use super::super::mixing::Method;
use super::super::spline;
use super::{ColorRamp, TABLE, around};
use crate::color::to_f32;
use crate::depth::Px;
use crate::space::{Own, Pixel, Space};

impl ColorRamp {
    /// The ramp's colours at even steps, for fast lookups.
    pub fn table(&self) -> Vec<Px> {
        let curve = (self.method == Method::Smooth).then(|| spline::trace(&self.stops));
        let last = (TABLE - 1) as f32;
        (0..TABLE)
            .map(|i| self.sample(i as f32 / last, curve.as_deref()))
            .collect()
    }

    /// The table in a picture's own values. Where those are not RGB they are
    /// what is mixed, whatever the method: black ink fades to paper as black
    /// ink alone, and Lab is even to the eye as it is.
    pub fn table_own<S: Space>(&self, own: &Own) -> Vec<S::Px> {
        if own.mixes_rgb() || self.noise.is_some() {
            return S::own(own, self.table());
        }
        let stops: Vec<Px> = self.stops.iter().map(|s| to_f32(s.color)).collect();
        let stops = S::own(own, stops);
        let last = (TABLE - 1) as f32;
        let at = |i: usize| {
            let t = i as f32 / last;
            let places = self.stops.iter().map(|s| (s.pos, s.mid));
            let Some((near, mut weights)) = around(places, t, self.smooth) else {
                return S::Px::default();
            };
            let four = near.map(|i| stops[i]);
            let alpha = self.weigh(t, four.map(|c| c[3]), &mut weights);
            S::Px::each(|c| {
                let sum: f32 = four.iter().zip(weights).map(|(s, w)| s[c] * w).sum();
                match c {
                    3 => alpha,
                    c => sum.clamp(four[1][c].min(four[2][c]), four[1][c].max(four[2][c])),
                }
            })
        };
        (0..TABLE).map(at).collect()
    }
}
