//! Painting coverage onto layer masks.

use super::gradient::GradientShape;
use super::selection_weights;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::tile::Plane;

/// True if the layer is visible and has a mask to paint on.
pub fn can_paint_mask(doc: &Document, id: LayerId) -> bool {
    doc.layer(id)
        .is_some_and(|l| l.props.visible && l.edited_mask().is_some())
}

/// Moves coverage inside canvas `rect` towards a value, over `base` (the mask
/// to start from). `target` gives the value and strength at each pixel.
pub(super) fn blend_mask(
    doc: &mut Document,
    id: LayerId,
    base: &Plane<u8>,
    rect: IRect,
    target: impl Fn(usize, i32, i32) -> (u8, f32),
) -> bool {
    if rect.is_empty() {
        return false;
    }
    let weights = selection_weights(doc, rect);
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    let (ox, oy) = layer.props.offset;
    let local = rect.translate(-ox, -oy);
    let Some(mask) = layer.edited_mask_mut() else {
        return false;
    };
    let mut out = base.read_rect(local);
    let width = rect.w as usize;
    for (i, value) in out.iter_mut().enumerate() {
        let x = rect.x + (i % width) as i32;
        let y = rect.y + (i / width) as i32;
        let (goal, strength) = target(i, x, y);
        let amount = strength.clamp(0.0, 1.0) * f32::from(weights[i]) / 255.0;
        if amount > 0.0 {
            let from = f32::from(*value);
            *value = (from + (f32::from(goal) - from) * amount + 0.5) as u8;
        }
    }
    mask.write_rect(local, &out);
    doc.mask_painted(id, rect);
    true
}

/// Sets the whole mask (or the selected part) to `value`.
pub fn fill_mask(doc: &mut Document, id: LayerId, value: u8, opacity: f32) -> bool {
    let Some(base) = doc.layer(id).and_then(|l| l.edited_mask().cloned()) else {
        return false;
    };
    let canvas = doc.canvas();
    blend_mask(doc, id, &base, canvas, |_, _, _| (value, opacity))
}

/// Fills canvas pixels where `region` (one value per canvas pixel) allows.
pub fn fill_mask_region(
    doc: &mut Document,
    id: LayerId,
    region: &[u8],
    value: u8,
    opacity: f32,
) -> bool {
    let Some(base) = doc.layer(id).and_then(|l| l.edited_mask().cloned()) else {
        return false;
    };
    let canvas = doc.canvas();
    if region.len() != canvas.area() {
        return false;
    }
    blend_mask(doc, id, &base, canvas, |i, _, _| {
        (value, opacity * f32::from(region[i]) / 255.0)
    })
}

/// A gradient from `ends.0` at `a` to `ends.1` at `b`.
pub fn gradient_mask(
    doc: &mut Document,
    id: LayerId,
    shape: GradientShape,
    (a, b): ((f32, f32), (f32, f32)),
    ends: (u8, u8),
    opacity: f32,
) -> bool {
    let Some(base) = doc.layer(id).and_then(|l| l.edited_mask().cloned()) else {
        return false;
    };
    let canvas = doc.canvas();
    blend_mask(doc, id, &base, canvas, |_, x, y| {
        let t = shape.position(a, b, (x as f32 + 0.5, y as f32 + 0.5));
        let (from, to) = (f32::from(ends.0), f32::from(ends.1));
        ((from + (to - from) * t + 0.5) as u8, opacity)
    })
}
