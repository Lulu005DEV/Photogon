//! What the sliders of Light and Effects do to a pixel.

use rayon::prelude::*;

use super::knobs::{
    BLACKS, CLARITY, CONTRAST, DEHAZE, EXPOSURE, HIGHLIGHTS, Knobs, SHADOWS, TEMPERATURE, TEXTURE,
    TINT, WHITES,
};
use super::plan::Plan;
use super::sample::Weights;
use super::space::{decode, encode, luma};
use super::tone;
use crate::depth::Px;

impl Plan {
    /// Temperature, tint and exposure of the masks. Theirs act on the light
    /// like a colored glass would.
    pub(super) fn expose(&self, px: &mut [Px], weights: &Weights) {
        if ![EXPOSURE, TEMPERATURE, TINT]
            .iter()
            .any(|&i| self.masks.iter().any(|m| m.1.0[i] != 0.0))
        {
            return;
        }
        px.par_iter_mut().enumerate().for_each(|(i, p)| {
            let mut add = Knobs::default();
            for (own, m) in weights.iter().zip(&self.masks) {
                add.add(&m.1, own[i]);
            }
            let gain = 2f32.powf(add.0[EXPOSURE]);
            let (warm, tint) = (add.0[TEMPERATURE] / 100.0, add.0[TINT] / 100.0);
            p[0] *= gain * (1.0 + 0.32 * warm + 0.05 * tint);
            p[1] *= gain * (1.0 - 0.18 * tint);
            p[2] *= gain * (1.0 - 0.40 * warm + 0.05 * tint).max(0.05);
        });
    }

    /// Haze, the regions of light, and the detail on them. `y` is the pixel's
    /// brightness.
    pub(super) fn light(
        &self,
        mut c: [f32; 3],
        (u, v): (f32, f32),
        y: f32,
        fine: f32,
        k: &Knobs,
    ) -> [f32; 3] {
        let raw = self.source.is_raw();
        let ev = k.0[EXPOSURE];
        let soft = (ev / 1.5).clamp(0.0, 1.0).max(if raw { 0.05 } else { 0.0 });
        let toned = [CONTRAST, HIGHLIGHTS, SHADOWS, WHITES, BLACKS, CLARITY]
            .iter()
            .any(|&i| k.0[i] != 0.0);
        let haze = k.0[DEHAZE] / 100.0;
        if !(raw || toned || haze != 0.0 || fine != 0.0 || soft > 0.0) {
            return c;
        }
        let mut y = y;
        // The base was found before the masks' exposure; it moves along.
        let moved = 2f32.powf(ev - self.settings.knobs.0[EXPOSURE]);
        let y0 = if moved == 1.0 {
            y
        } else {
            encode(decode(y) / moved)
        };
        let base = self.base.as_ref().map_or(y0, |f| f.at(u, v, y0).max(0.0));
        let mut base = if moved == 1.0 {
            base
        } else {
            encode(decode(base) * moved)
        };
        if haze != 0.0
            && let Some((fit, air)) = &self.haze
        {
            let gray = luma(*air);
            let thick = decode(fit.at(u, v, y0).clamp(0.0, 1.0)) / gray;
            let (t, veil) = if haze > 0.0 {
                ((1.0 - haze * 0.92 * thick.clamp(0.0, 1.0)).max(0.12), 0.0)
            } else {
                (1.0, -haze * (0.18 + 0.45 * thick.clamp(0.0, 1.0)))
            };
            let clear = |x: f32, a: f32| {
                let x = ((x - a) / t + a).max(0.0);
                x + (a - x) * veil
            };
            c = std::array::from_fn(|i| clear(c[i], air[i]));
            base = encode(clear(decode(base), gray));
            y = encode(luma(c).max(0.0));
        }
        let mut own = *k;
        if raw {
            // A raw photo is flat by nature; this is where it starts.
            own.0[CONTRAST] += 22.0;
        }
        let lies = tone::base(base, &own);
        let mut to = lies + (y - base) * tone::detail(base, k) + fine * k.0[TEXTURE] / 100.0 * 1.6;
        to = tone::shoulder(to.max(0.0), soft);
        let by = decode(to) / decode(y).max(1e-6);
        c.map(|v| v * by.min(64.0))
    }
}
