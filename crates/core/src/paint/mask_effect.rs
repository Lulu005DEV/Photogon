//! Filters and adjustments run on a layer mask.

use crate::doc::{Document, Layer, LayerId};
use crate::geom::IRect;

/// Runs `effect` on the mask of layer `id`. The mask is shown to the effect as
/// a grey layer on a scratch document with the same selection, so every filter
/// and adjustment works unchanged and the selection limits it as usual. The
/// result is written back to the mask.
pub fn through_mask(
    doc: &mut Document,
    id: LayerId,
    effect: impl FnOnce(&mut Document, LayerId) -> bool,
) -> bool {
    let canvas = doc.canvas();
    let Some(layer) = doc.layer(id) else {
        return false;
    };
    let Some(mask) = layer.edited_mask() else {
        return false;
    };
    let (dx, dy) = layer.props.offset;
    let local: IRect = canvas.translate(-dx, -dy);
    let grey: Vec<[f32; 4]> = mask
        .read_rect(local)
        .iter()
        .map(|&v| {
            let g = f32::from(v) / 255.0;
            [g, g, g, 1.0]
        })
        .collect();
    let mut scratch = Document::new(canvas.w as u32, canvas.h as u32, None);
    let mut layer = Layer::raster(scratch.allocate_id(), "Mask");
    layer.write_canvas(canvas, &grey);
    let scratch_id = scratch.insert_top(layer);
    scratch.selection = doc.selection.clone();
    if !effect(&mut scratch, scratch_id) {
        return false;
    }
    let Some(done) = scratch.layer(scratch_id) else {
        return false;
    };
    let values: Vec<u8> = done
        .read_canvas(canvas)
        .iter()
        .map(|p| {
            let luma = 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2];
            (luma.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
        })
        .collect();
    let Some(mask) = doc.layer_mut(id).and_then(|l| l.edited_mask_mut()) else {
        return false;
    };
    mask.write_rect(local, &values);
    doc.mask_painted(id, canvas);
    true
}
