//! Moving, scaling, rotating and bending the selected pixels of a layer.

use super::deform::Deform;
use super::planes::transform_pixels;
use super::resample::Quality;
use crate::doc::{Document, LayerId};
use crate::paint::blend_pixel;
use crate::select::apart::{Side, apart};
use crate::select::pixels;

/// Transforms only the selected pixels of a raster layer, leaving a copy
/// behind with `keep`. The selection itself is left for the caller to move.
pub(super) fn transform_selected(
    doc: &mut Document,
    id: LayerId,
    map: &Deform,
    quality: Quality,
    keep: bool,
) -> bool {
    doc.active = Some(id);
    let piece = apart(doc, id, Side::Taken).unwrap_or_else(|| doc.clone());
    if pixels::picked(doc).is_none() || !keep && !pixels::clear(doc, id) {
        return false;
    }
    doc.on_sheets(|doc| {
        let mut piece = piece.clone();
        piece.look_at(doc.info.sheet);
        carry_selected(doc, &piece, id, (map, quality))
    })
}

/// Lays what is chosen in `piece` over the layer, deformed.
fn carry_selected(
    doc: &mut Document,
    piece: &Document,
    id: LayerId,
    (map, quality): (&Deform, Quality),
) -> bool {
    let Some((rect, data)) = pixels::lifted(piece) else {
        return false;
    };
    let (to, moved) = transform_pixels(&data, rect, map.clone(), quality);
    if let Some(layer) = doc.layer_mut(id) {
        let mut under = layer.read_canvas(to);
        for (dst, src) in under.iter_mut().zip(moved) {
            *dst = blend_pixel(*dst, src, 1.0);
        }
        layer.write_canvas(to, &under);
    }
    true
}
