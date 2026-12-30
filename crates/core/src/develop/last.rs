//! What is done to the picture as it is shown: sharpening, Defringe, the
//! glow, the vignette and the grain.

use rayon::prelude::*;

use super::area::Field;
use super::block::Block;
use super::knobs::SHARPNESS;
use super::plan::Plan;
use super::sample::Weights;
use super::space::{decode, hue_gap, lch, oklab, smooth};
use super::{detail, finish, glow};
use crate::depth::Px;
use crate::geom::IRect;

impl Plan {
    /// Sharpening and Defringe, on the picture as it is shown.
    pub(super) fn crisp(&self, px: &mut [Px], w: usize, h: usize, scale: f32, weights: &Weights) {
        let d = &self.settings;
        let shown = |p: &Px| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
        let more = self.added(weights, SHARPNESS);
        let o = &d.optics;
        let fringed = o.purple > 0.0 || o.green > 0.0;
        if d.sharpen[0] <= 0.0 && more.is_none() && !fringed {
            return;
        }
        let y = Field::from(w, h, |i| shown(&px[i]));
        if let Some(add) = detail::sharpened(&y, &d.sharpen, scale, more.as_deref()) {
            px.par_iter_mut().zip(&add.v).for_each(|(p, a)| {
                (0..3).for_each(|k| p[k] = (p[k] + a).clamp(0.0, 1.0));
            });
        }
        if fringed {
            let steep = detail::steep(&y, scale);
            px.par_iter_mut().zip(&steep.v).for_each(|(p, s)| {
                let edge = smooth(0.08, 0.35, *s);
                if edge > 0.0 {
                    let c = fringe(&[p[0], p[1], p[2]], o.purple, &o.purple_hues, 262.0, edge);
                    let c = fringe(&c, o.green, &o.green_hues, 100.0, edge);
                    (p[0], p[1], p[2]) = (c[0], c[1], c[2]);
                }
            });
        }
    }

    pub(super) fn last(&self, out: &mut Block, rect: IRect, scale: f32, all: (f32, f32)) {
        let d = &self.settings;
        if let Some(g) = &self.glow {
            glow::lay_over(g, &mut out.px, out.w, (rect.x as f32, rect.y as f32), all);
        }
        if d.vignette[0] == 0.0 && d.grain[0] <= 0.0 {
            return;
        }
        let w = out.w;
        out.px.par_iter_mut().enumerate().for_each(|(i, p)| {
            let x = rect.x as f32 + (i % w) as f32 + 0.5;
            let y = rect.y as f32 + (i / w) as f32 + 0.5;
            let c = [p[0], p[1], p[2]];
            let at = (x / all.0 * 2.0 - 1.0, y / all.1 * 2.0 - 1.0);
            let c = finish::vignette(c, at, all.0 / all.1, &d.vignette);
            let c = finish::grain(c, x / scale, y / scale, &d.grain);
            *p = [c[0], c[1], c[2], p[3]];
        });
    }
}

/// Takes the color out of an edge if its hue is in `hues`, 0 to 100 along
/// 100 degrees from `start`.
fn fringe(c: &[f32; 3], amount: f32, hues: &[f32; 2], start: f32, edge: f32) -> [f32; 3] {
    if amount <= 0.0 {
        return *c;
    }
    let [_, chroma, hue] = lch(oklab(c.map(decode)));
    let (from, to) = (start + hues[0], start + hues[1]);
    let (middle, half) = ((from + to) / 2.0, ((to - from) / 2.0).max(2.0));
    let away = hue_gap(middle, hue).abs() / half;
    let much = (1.0 - smooth(0.8, 1.5, away))
        * edge
        * (amount / 10.0).min(1.0)
        * smooth(0.01, 0.04, chroma);
    let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    c.map(|v| v + (y - v) * much)
}
