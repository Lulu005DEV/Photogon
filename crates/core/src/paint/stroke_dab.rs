//! Painting one dab into the stroke's coverage, tint and dual planes.

use super::BrushSettings;
use super::dab::Dab;
use super::meeting::Meeting;
use super::stroke::Stroke;
use crate::geom::IRect;
use crate::rows::rows;

fn around(x: f32, y: f32, size: f32, canvas: IRect) -> IRect {
    let r = size / 2.0 + 1.0;
    IRect::from_corners(
        (x - r).floor() as i32,
        (y - r).floor() as i32,
        (x + r).ceil() as i32,
        (y + r).ceil() as i32,
    )
    .intersect(canvas)
}

impl Stroke {
    /// What the texture lets through at each pixel of `rect`. It acts on
    /// the finished stroke, so it stays put on the canvas as the brush moves.
    pub(super) fn texture_rect(&self, rect: IRect) -> Option<Vec<f32>> {
        if !self.brush.texture.enabled || self.brush.texture.each_tip {
            return None;
        }
        let width = rect.w as usize;
        Some(
            (0..rect.area())
                .map(|i| {
                    let px = (rect.x + (i % width) as i32) as f32 + 0.5;
                    let py = (rect.y + (i / width) as i32) as f32 + 0.5;
                    self.texture_at(px, py)
                })
                .collect(),
        )
    }

    /// What the texture lets through at a canvas point at its full depth, 0
    /// to 1.
    fn texture_at(&self, px: f32, py: f32) -> f32 {
        let t = self.brush.texture;
        let Some(mask) = self.images.texture.as_deref() else {
            return 1.0;
        };
        let scale = (t.scale / 100.0).clamp(0.05, 20.0);
        let mut v = mask.sample_tiled(px / scale, py / scale);
        if t.brightness != 0.0 || t.contrast != 0.0 {
            let c = t.contrast.clamp(-1.0, 1.0);
            let gain = if c > 0.0 {
                1.0 / (1.0 - 0.99 * c)
            } else {
                1.0 + c
            };
            v = ((v - 0.5) * gain + 0.5 + t.brightness).clamp(0.0, 1.0);
        }
        if t.invert { 1.0 - v } else { v }
    }

    /// Adds one dab to the coverage plane and returns the pixels it touched.
    pub(super) fn paint_dab(&mut self, canvas: IRect, dab: &Dab) -> IRect {
        let rect = around(dab.x, dab.y, dab.size, canvas);
        if rect.is_empty() {
            return rect;
        }
        let alike = self.likeness_rect(rect, (dab.x, dab.y));
        let mut cover = self.coverage.read_rect(rect);
        let dual = self.dual.as_ref().map(|d| d.read_rect(rect));
        // The other ways the two tips can meet are for the whole stroke.
        let meets = self.brush.dual.mode == Meeting::Multiply;
        let mut tint = self.tint.as_ref().map(|t| t.read_rect(rect));
        let width = rect.w as usize;
        let brush = self.brush;
        let own = self.tuft.as_mut().and_then(|t| t.picture(&brush, dab));
        let grain = brush.texture;
        let grainy = grain.enabled && grain.each_tip;
        // How much each pixel gets, which no other pixel has a say in.
        let mut adds = vec![0.0_f32; cover.len()];
        let lay = brush.lay(dab);
        rows(&mut adds, width, |y, row| {
            let py = (rect.y + y as i32) as f32 + 0.5;
            for (x, add) in row.iter_mut().enumerate() {
                let (i, px) = (y * width + x, (rect.x + x as i32) as f32 + 0.5);
                let mut tip = brush.tip_with(&self.images, own.as_ref(), &lay, (px, py));
                if tip <= 0.0 {
                    continue;
                }
                if grainy {
                    let v = self.texture_at(px, py);
                    tip = grain.mode.at_depth(tip, v, dab.depth);
                }
                *add = tip * dab.flow;
                if let Some(a) = &alike {
                    *add *= a[i];
                }
                if let Some(d) = dual.as_ref().filter(|_| meets) {
                    *add *= f32::from(d[i]) / 255.0;
                }
            }
        });
        for (i, slot) in cover.iter_mut().enumerate() {
            let add = adds[i];
            if add <= 0.0 {
                continue;
            }
            let old = f32::from(*slot) / 255.0;
            // A dab fills up to its own opacity and never takes paint away.
            let most = (dab.opacity - old).max(0.0);
            let next = (*slot).max(((old + most * add) * 255.0 + 0.5) as u8);
            if let (Some(t), Some(colour)) = (&mut tint, dab.colour) {
                // The dab's colour counts for its share of the new coverage.
                let share = (f32::from(next) - f32::from(*slot)) / f32::from(next.max(1));
                for k in 0..3 {
                    let was = f32::from(t[i][k]);
                    t[i][k] = (was + (f32::from(colour[k]) - was) * share + 0.5) as u8;
                }
            }
            *slot = next;
        }
        self.coverage.write_rect(rect, &cover);
        if let (Some(plane), Some(data)) = (&mut self.tint, &tint) {
            plane.write_rect(rect, data);
        }
        self.touched = self.touched.union(rect);
        rect
    }

    /// One dab of a dual brush's second tip.
    pub(super) fn paint_second(&mut self, canvas: IRect, at: (f32, f32), flip: bool) -> IRect {
        let spec = self.brush.dual;
        let rect = around(at.0, at.1, spec.size, canvas);
        let Some(plane) = self.dual.as_mut() else {
            return IRect::EMPTY;
        };
        let round = BrushSettings {
            hardness: spec.hardness,
            ..BrushSettings::default()
        };
        let mask = self.images.dual.as_deref();
        plane.update_rect(rect, |x, y, old| {
            let (dx, dy) = (x as f32 + 0.5 - at.0, y as f32 + 0.5 - at.1);
            let dx = if flip { -dx } else { dx };
            let c = match mask {
                Some(m) => {
                    let scale = spec.size / m.w.max(m.h) as f32;
                    m.sample(dx / scale + m.w as f32 / 2.0, dy / scale + m.h as f32 / 2.0)
                }
                None => round.coverage_sized(spec.size, dx.hypot(dy)),
            };
            let old_f = f32::from(old) / 255.0;
            old.max(((old_f + (1.0 - old_f) * c) * 255.0 + 0.5) as u8)
        });
        if spec.mode == Meeting::Multiply {
            // It counts for the dabs that come after it.
            IRect::EMPTY
        } else {
            rect
        }
    }
}
