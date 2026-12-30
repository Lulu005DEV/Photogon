//! Drawing a smart object: the original, where its transform puts it, then
//! each of its filters, as far as their mask lets them show.

use std::sync::Arc;

use rayon::prelude::*;

use super::smart_filter::Kept;
use super::{Document, Layer, LayerId, LayerKind, SmartFilter, SmartSpec, SmartWork};
use crate::blend::BlendMode;
use crate::geom::IRect;
use crate::space::LayWhole;
use crate::tile::{InkPx, Pixels, Plane, tiles_in};
use crate::transform::{Quality, shift_plane, transform_plane};

/// Straight-alpha mix of two pictures, `t` of the second.
pub(super) fn blend(before: InkPx, after: InkPx, t: f32) -> InkPx {
    let alpha = before[3] + (after[3] - before[3]) * t;
    if alpha <= 0.0 {
        return [0.0; 5];
    }
    let c = |i: usize| (before[i] * before[3] * (1.0 - t) + after[i] * after[3] * t) / alpha;
    [c(0), c(1), c(2), alpha, c(4)]
}

fn mix(before: InkPx, after: InkPx, (f, lay): (&SmartFilter, LayWhole)) -> InkPx {
    let t = f.opacity.clamp(0.0, 1.0);
    if f.blend != BlendMode::Normal {
        let mut top = after;
        top[3] *= t;
        // Photoshop takes this opacity for one of the fill.
        return lay(before, top, f.blend, t);
    }
    blend(before, after, t)
}

/// `f` of every pixel of two pictures, tile by tile.
fn joined(
    a: &Pixels,
    b: &Pixels,
    f: impl Fn(IRect, &[InkPx], &[InkPx]) -> Vec<InkPx> + Sync,
) -> Pixels {
    let area = a.alpha_bounds().union(b.alpha_bounds());
    let parts: Vec<(IRect, Vec<InkPx>)> = tiles_in(area)
        .collect::<Vec<_>>()
        .into_par_iter()
        .map(|c| {
            let part = c.rect().intersect(area);
            (part, f(part, &a.read_inks(part), &b.read_inks(part)))
        })
        .collect();
    let mut out = Pixels::new(a.store());
    for (part, data) in parts {
        out.write_inks(part, &data);
    }
    out.prune();
    out
}

fn blend_result(before: &Pixels, after: &Pixels, f: &SmartFilter, lay: LayWhole) -> Pixels {
    if f.opacity >= 1.0 && f.blend == BlendMode::Normal {
        return after.clone();
    }
    joined(before, after, |_, a, b| {
        a.iter()
            .zip(b)
            .map(|(x, y)| mix(*x, *y, (f, lay)))
            .collect()
    })
}

/// The filtered picture where the mask is white, the plain one where it is
/// black.
pub(super) fn through(kept: &Kept, mask: &Plane<u8>) -> Pixels {
    joined(&kept.before, &kept.after, |part, a, b| {
        let much = mask.read_rect(part);
        let pairs = a.iter().zip(b).zip(much);
        pairs
            .map(|((x, y), m)| blend(*x, *y, f32::from(m) / 255.0))
            .collect()
    })
}

/// Runs a filter over a picture of canvas size without touching a document.
fn run(doc: &Document, pixels: &Pixels, work: &SmartWork) -> Pixels {
    let mut scratch = Document::empty(doc.width, doc.height);
    scratch.depth = doc.depth;
    scratch.info = doc.info.clone();
    let mut layer = Layer::raster(scratch.allocate_id(), "filtered");
    layer.pixels = pixels.clone();
    let id = scratch.insert_top(layer);
    scratch.apply_work(id, work);
    scratch
        .layer(id)
        .map_or_else(|| pixels.clone(), |l| l.pixels.clone())
}

impl Document {
    pub(super) fn smart_mut(&mut self, id: LayerId) -> Option<&mut SmartSpec> {
        match &mut self.layer_mut(id)?.props.kind {
            LayerKind::Smart(spec) => Some(spec),
            _ => None,
        }
    }

    /// Folds a move of the layer into where the smart object lies, so that
    /// the picture stays where it was put. The masks stay on the canvas too.
    pub(super) fn settle_smart(&mut self, id: LayerId) {
        let Some(layer) = self.layer_mut(id) else {
            return;
        };
        let (dx, dy) = layer.props.offset;
        let LayerKind::Smart(spec) = &mut layer.props.kind else {
            return;
        };
        if (dx, dy) == (0, 0) {
            return;
        }
        spec.transform[4] += f64::from(dx);
        spec.transform[5] += f64::from(dy);
        if let Some(plane) = &mut spec.filter_mask.plane {
            *plane = shift_plane(plane, dx, dy);
        }
        if let Some(frame) = &mut spec.frame {
            frame.shift(dx, dy);
        }
        if let Some(mask) = &mut layer.mask {
            *mask = shift_plane(mask, dx, dy);
        }
        layer.props.offset = (0, 0);
    }

    /// A smart layer as it would be without its filters, in canvas
    /// coordinates.
    pub(crate) fn unfiltered(&self, id: LayerId) -> Pixels {
        let empty = || Pixels::new(self.store());
        let Some(layer) = self.layer(id) else {
            return empty();
        };
        let LayerKind::Smart(spec) = &layer.props.kind else {
            return empty();
        };
        let mut spec = spec.as_ref().clone();
        spec.transform[4] += f64::from(layer.props.offset.0);
        spec.transform[5] += f64::from(layer.props.offset.1);
        let made = self.source(spec.source).and_then(|source| {
            let map = spec.deform(source.area())?;
            Some(transform_plane(
                &source.pixels,
                source.area(),
                map,
                Quality::Automatic,
            ))
        });
        made.unwrap_or_else(empty)
    }

    /// What the filters of a smart object make of it, everywhere.
    pub(super) fn filtered(&self, spec: &SmartSpec, before: Pixels) -> Kept {
        let mut after = before.clone();
        if !spec.filters_off {
            for f in spec.filters.iter().filter(|f| f.enabled) {
                after = blend_result(&after, &run(self, &after, &f.work), f, self.lay_whole());
            }
        }
        Kept {
            before,
            after,
            from_file: false,
        }
    }

    /// Draws a smart layer's pixels again from its original.
    pub fn refresh_smart(&mut self, id: LayerId) {
        self.settle_smart(id);
        let Some(LayerKind::Smart(spec)) = self.layer(id).map(|l| &l.props.kind) else {
            return;
        };
        let Some(source) = self.source(spec.source) else {
            if spec.frame.is_some() {
                let empty = Pixels::new(self.store());
                self.layer_mut(id)
                    .into_iter()
                    .for_each(|l| l.pixels = empty.clone());
            }
            return;
        };
        let Some(map) = spec.deform(source.area()) else {
            return;
        };
        let before = transform_plane(&source.pixels, source.area(), map, Quality::Automatic);
        let kept = self.filtered(spec, before);
        let mask = &spec.filter_mask;
        let pixels = match &mask.plane {
            Some(plane) if !mask.off && !mask.shows_all() => through(&kept, plane),
            _ => kept.after.clone(),
        };
        let pixels = match &spec.frame {
            Some(frame) => frame.cut(&pixels, (0, 0)),
            None => pixels,
        };
        // Only worth its room while the mask is being painted.
        let kept = (mask.edited && mask.plane.is_some()).then(|| Arc::new(kept));
        if let Some(spec) = self.smart_mut(id) {
            spec.filter_mask.kept = kept;
        }
        if let Some(layer) = self.layer_mut(id) {
            layer.pixels = pixels;
        }
    }
}
