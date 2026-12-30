//! Magic Eraser: one click clears every pixel like the one clicked.

use super::can_paint;
use super::fill::{FloodSettings, flood_mask, on_picked};
use crate::doc::{Document, LayerId};

/// Clears the pixels of `layer` that the click at `seed` picks out, by
/// `opacity` (0 to 1). Returns false if nothing could be erased.
pub fn magic_erase(
    doc: &mut Document,
    layer: LayerId,
    seed: (i32, i32),
    opacity: f32,
    anti_alias: bool,
    settings: FloodSettings,
) -> bool {
    if !can_paint(doc, layer) {
        return false;
    }
    let settings = FloodSettings {
        smooth: anti_alias,
        ..settings
    };
    let Some(mask) = flood_mask(doc, seed, settings) else {
        return false;
    };
    let whole = opacity >= 1.0;
    on_picked(doc, layer, mask, whole, |doc, mask| {
        doc.on_sheets(|doc| erase(doc, layer, opacity, mask))
    })
}

fn erase(doc: &mut Document, layer: LayerId, opacity: f32, mask: &[u8]) -> bool {
    let canvas = doc.canvas();
    let Some(target) = doc.layer_mut(layer) else {
        return false;
    };
    let mut pixels = target.read_canvas(canvas);
    let mut changed = false;
    for (px, m) in pixels.iter_mut().zip(mask) {
        let amount = f32::from(*m) / 255.0 * opacity;
        if amount > 0.0 && px[3] > 0.0 {
            px[3] *= 1.0 - amount;
            changed = true;
        }
    }
    if changed {
        target.write_painted(canvas, &pixels);
    }
    changed
}
