//! Rebuilding the layer, mask or selection from the stroke's coverage.

use super::brush::Place;
use super::mask::blend_mask;
use super::meeting::Meeting;
use super::stroke::Stroke;
use super::stroke_kit::StrokeMode;
use super::{blend_with, selection_weights};
use crate::blend::BlendMode;
use crate::color::to_f32;
use crate::depth::Px;
use crate::doc::Document;
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::rows::rows;
use crate::space::Lay;

/// Watercolour: a full stroke is half clear, and paint gathers where its
/// coverage falls away.
fn wet(c: f32) -> f32 {
    0.5 * c + 2.4 * c * (1.0 - c)
}

impl Stroke {
    /// How strongly the stroke acts at each pixel of `rect`, 0 to 1: its
    /// coverage with wet edges, texture and opacity.
    fn amounts(&self, rect: IRect) -> Vec<f32> {
        let texture = self.texture_rect(rect);
        let coverage = self.coverage.read_rect(rect);
        let t = self.brush.texture;
        let meets = self.brush.dual.mode;
        let second = self.dual.as_ref().filter(|_| meets != Meeting::Multiply);
        let second = second.map(|d| d.read_rect(rect));
        let mut out = vec![0.0; coverage.len()];
        let w = rect.w as usize;
        rows(&mut out, w, |y, row| {
            for (x, out) in row.iter_mut().enumerate() {
                let i = y * w + x;
                if coverage[i] == 0 && second.is_none() && texture.is_none() {
                    continue;
                }
                let mut c = f32::from(coverage[i]) / 255.0;
                if let Some(d) = &second {
                    c = meets.of(c, f32::from(d[i]) / 255.0);
                }
                if self.brush.wet_edges {
                    c = wet(c);
                }
                if let Some(v) = &texture {
                    c = t.mode.at_depth(c, v[i], t.depth);
                }
                *out = (c * self.brush.opacity).clamp(0.0, 1.0);
            }
        });
        out
    }

    /// What an effect tool makes of the pixels of `rect` (canvas space).
    fn rework(&self, doc: &Document, rect: IRect) -> Vec<Px> {
        let StrokeMode::Effect(effect) = &self.mode else {
            return Vec::new();
        };
        let (ox, oy) = self.offset;
        let read = |r: IRect| match &self.seen {
            Some(picture) => doc.render_from(picture, r),
            None => self.base.read_on(doc.info.sheet, r.translate(-ox, -oy)),
        };
        let run = |read: &dyn Fn(IRect) -> Vec<Px>| {
            effect.run(read, rect, doc.canvas(), self.brush.size, self.gentle)
        };
        // Lighter, darker and duller are not said in Lab's a and b.
        if doc.info.mode == ColorMode::Lab && !effect.is_even() {
            return self.own.colors(run(&|r| self.own.shown(read(r))));
        }
        run(&read)
    }

    /// Rebuilds the layer's pixels inside `rect`.
    pub(super) fn compose(&mut self, doc: &mut Document, rect: IRect) {
        if rect.is_empty() {
            return;
        }
        let amounts = self.amounts(rect);
        if let StrokeMode::Mask(value) = self.mode {
            blend_mask(doc, self.layer, &self.base_mask, rect, |i, _, _| {
                (value, amounts[i])
            });
            return;
        }
        if let StrokeMode::Selection(value) = self.mode {
            let before = self.base_mask.read_rect(rect);
            let out: Vec<u8> = before
                .iter()
                .zip(&amounts)
                .map(|(&old, &amount)| {
                    (f32::from(old) + (f32::from(value) - f32::from(old)) * amount + 0.5) as u8
                })
                .collect();
            let mut plane = doc
                .selection
                .take()
                .unwrap_or_else(|| self.base_mask.clone());
            plane.write_rect(rect, &out);
            doc.selection = Some(plane);
            return;
        }
        doc.on_sheets(|doc| self.recompose(doc, rect, &amounts));
    }

    /// The same for the numbers that are in view.
    fn recompose(&self, doc: &mut Document, rect: IRect, amounts: &[f32]) {
        let (own, lay) = (doc.own(), doc.lay());
        let weights = selection_weights(doc, rect);
        let copied = match &self.mode {
            StrokeMode::Clone(from) | StrokeMode::Restore(from) => from.read(doc, rect),
            _ => Vec::new(),
        };
        let tint = self.tint.as_ref().map(|t| {
            let px = t
                .read_rect(rect)
                .into_iter()
                .map(|[r, g, b]| to_f32([r, g, b, 255]));
            own.colors(px.collect())
        });
        let plain = match self.mode {
            StrokeMode::Paint(color) => own.color(color),
            _ => [0.0; 4],
        };
        let reworked = self.rework(doc, rect);
        let (ox, oy) = self.offset;
        let sheet = doc.info.sheet;
        let Some(layer) = doc.layer_mut(self.layer) else {
            return;
        };
        let mut out = self.base.read_on(sheet, rect.translate(-ox, -oy));
        let (blend, place) = ((self.brush.blend, lay), self.brush.place);
        let (mode, over) = (&self.mode, self.seen.is_some());
        let w = rect.w as usize;
        let one = |i: usize, px: &mut Px| {
            let amount = amounts[i] * f32::from(weights[i]) / 255.0;
            if amount <= 0.0 {
                return;
            }
            *px = match mode {
                StrokeMode::Paint(_) | StrokeMode::Clone(_) | StrokeMode::Restore(_)
                    if place == Place::Clear =>
                {
                    [px[0], px[1], px[2], px[3] * (1.0 - amount)]
                }
                StrokeMode::Paint(_) if place == Place::Behind => {
                    let c = tint.as_ref().map_or(plain, |t| t[i]);
                    behind(*px, [c[0], c[1], c[2], plain[3]], amount)
                }
                StrokeMode::Clone(_) | StrokeMode::Restore(_) if place == Place::Behind => {
                    behind(*px, copied[i], amount)
                }
                StrokeMode::Paint(_) => {
                    let c = tint.as_ref().map_or(plain, |t| t[i]);
                    blend_with(*px, [c[0], c[1], c[2], plain[3]], amount, blend)
                }
                StrokeMode::Clone(_) => blend_with(*px, copied[i], amount, blend),
                StrokeMode::Restore(_) if blend.0 == BlendMode::Normal => {
                    through_clear(*px, copied[i], amount)
                }
                StrokeMode::Restore(_) => blend_with(*px, copied[i], amount, blend),
                // What was seen on other layers is laid over this one.
                StrokeMode::Effect(_) if over => blend_with(*px, reworked[i], amount, blend),
                StrokeMode::Effect(_) => {
                    mix(*px, blend_with_whole(*px, reworked[i], blend), amount)
                }
                StrokeMode::Erase => [px[0], px[1], px[2], px[3] * (1.0 - amount)],
                StrokeMode::Mask(_) | StrokeMode::Selection(_) => *px,
            };
        };
        rows(&mut out, w, |y, row| {
            row.iter_mut()
                .enumerate()
                .for_each(|(x, px)| one(y * w + x, px));
        });
        layer.write_painted(rect, &out);
    }
}

/// `a` moved `t` of the way to `b`, channel by channel.
fn mix(a: Px, b: Px, t: f32) -> Px {
    [0, 1, 2, 3].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// `new` under `old`: only what `old` leaves clear is filled.
fn behind(old: Px, new: Px, amount: f32) -> Px {
    let more = new[3] * amount * (1.0 - old[3]);
    let alpha = old[3] + more;
    if more <= 0.0 {
        return old;
    }
    let part = |k: usize| (old[k] * old[3] + new[k] * more) / alpha;
    [part(0), part(1), part(2), alpha]
}

/// `new` in place of `old`, mixed the way `mode` says.
fn blend_with_whole(old: Px, new: Px, mode: (BlendMode, Lay)) -> Px {
    match mode.0 {
        BlendMode::Normal => new,
        _ => blend_with(old, new, 1.0, mode),
    }
}

/// `a` moved `t` of the way to `b`, where either may be clear: a clear
/// pixel's hidden colour does not show through.
fn through_clear(a: Px, b: Px, t: f32) -> Px {
    let alpha = a[3] + (b[3] - a[3]) * t;
    if alpha <= 1e-6 {
        return [0.0; 4];
    }
    let part = |k: usize| (a[k] * a[3] * (1.0 - t) + b[k] * b[3] * t) / alpha;
    [part(0), part(1), part(2), alpha]
}
