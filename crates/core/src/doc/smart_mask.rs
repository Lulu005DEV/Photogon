//! The mask of a smart object's filters: painting on it and showing it.

use std::sync::Arc;

use super::smart_filter::Kept;
use super::smart_render::{blend, through};
use super::{Document, LayerId, LayerKind, SmartSpec};
use crate::Pixels;
use crate::geom::IRect;
use crate::tile::InkPx;

impl Document {
    /// Turns painting on the mask of the filters of `id` on, and that of
    /// every other layer off. No step of the history.
    pub fn edit_filter_mask(&mut self, id: Option<LayerId>) {
        for (this, layer) in &mut self.layers {
            if let LayerKind::Smart(spec) = &mut layer.props.kind {
                let mask = &mut spec.filter_mask;
                mask.edited = Some(*this) == id && mask.plane.is_some();
                if !mask.edited && mask.kept.as_ref().is_some_and(|k| !k.from_file) {
                    mask.kept = None;
                }
            }
        }
    }

    /// For a layer whose pixels came from a file with the filters everywhere,
    /// as Photoshop saves them: the mask hides them where it should.
    pub(crate) fn mask_opened_filters(&mut self, id: LayerId) {
        let masked = |s: &&SmartSpec| !s.filter_mask.shows_all() && s.filter_mask.plane.is_some();
        let Some(after) = self
            .layer(id)
            .filter(|l| matches!(&l.props.kind, LayerKind::Smart(s) if masked(&s.as_ref())))
            .map(|l| l.pixels.clone())
        else {
            return;
        };
        let before = self.unfiltered(id);
        if let Some(spec) = self.smart_mut(id) {
            let from_file = true;
            spec.filter_mask.kept = Some(Arc::new(Kept {
                before,
                after,
                from_file,
            }));
            self.show_filter_mask(id, None);
        }
    }

    /// The pixels of a smart layer with its filters everywhere, if their mask
    /// hides them somewhere, in the layer's own coordinates.
    pub(crate) fn filtered_everywhere(&self, id: LayerId) -> Option<Pixels> {
        let LayerKind::Smart(spec) = &self.layer(id)?.props.kind else {
            return None;
        };
        let mask = &spec.filter_mask;
        if mask.off || mask.shows_all() || mask.plane.is_none() || spec.frame.is_some() {
            return None;
        }
        if let Some(kept) = &mask.kept {
            return Some(kept.after.clone());
        }
        // On the canvas, where filters work, and then back to where the layer
        // has its pixels.
        let whole = self.filtered(spec, self.unfiltered(id)).after;
        let ((dx, dy), area) = (self.layer(id)?.props.offset, whole.alpha_bounds());
        let mut out = Pixels::new(whole.store());
        out.write_inks(area.translate(-dx, -dy), &whole.read_inks(area));
        Some(out)
    }

    /// Draws a smart layer again after only the mask of its filters changed,
    /// in `area` of the canvas or everywhere.
    pub fn show_filter_mask(&mut self, id: LayerId, area: Option<IRect>) {
        let Some(LayerKind::Smart(spec)) = self.layer(id).map(|l| &l.props.kind) else {
            return;
        };
        let mask = &spec.filter_mask;
        let (Some(plane), Some(kept)) = (mask.plane.clone(), mask.kept.clone()) else {
            return self.refresh_smart(id);
        };
        let off = mask.off;
        if let Some(frame) = &spec.frame {
            let whole = if off {
                kept.after.clone()
            } else {
                through(&kept, &plane)
            };
            let pixels = frame.cut(&whole, (0, 0));
            self.layer_mut(id)
                .into_iter()
                .for_each(|l| l.pixels = pixels.clone());
            return;
        }
        let Some(layer) = self.layer_mut(id) else {
            return;
        };
        let (dx, dy) = layer.props.offset;
        match area.map(|a| a.translate(-dx, -dy)) {
            _ if off => layer.pixels = kept.after.clone(),
            None => layer.pixels = through(&kept, &plane),
            Some(part) => {
                let (a, b) = (kept.before.read_inks(part), kept.after.read_inks(part));
                let much = plane.read_rect(part);
                let pairs = a.iter().zip(&b).zip(much);
                let data: Vec<InkPx> = pairs
                    .map(|((x, y), m)| blend(*x, *y, f32::from(m) / 255.0))
                    .collect();
                layer.pixels.write_inks(part, &data);
            }
        }
    }

    /// Call after painting on a layer's mask: if it is the one of a smart
    /// object's filters, the picture changes with it.
    pub(crate) fn mask_painted(&mut self, id: LayerId, area: IRect) {
        let on_filters = self
            .smart_mut(id)
            .is_some_and(|s| s.filter_mask.edited && s.filter_mask.plane.is_some());
        if on_filters {
            self.show_filter_mask(id, Some(area));
        }
    }
}
