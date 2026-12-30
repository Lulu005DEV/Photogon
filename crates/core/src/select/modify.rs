//! Feather, expand and contract.

use super::{Coverage, SelectOp, apply, bounds};
use crate::doc::Document;
use crate::filter::{blur, distance};
use crate::geom::IRect;

/// The shape blurred by `radius`, spreading beyond its original edges.
pub(super) fn feathered(shape: &Coverage, radius: f32, canvas: IRect) -> Coverage {
    let reach = (radius * 3.0).ceil() as i32;
    let rect = shape.rect.inflate(reach).intersect(canvas);
    if shape.rect.is_empty() || rect.is_empty() {
        return Coverage::empty();
    }
    let mut data = Vec::with_capacity(rect.area());
    for y in rect.y..rect.bottom() {
        data.extend((rect.x..rect.right()).map(|x| f32::from(shape.at(x, y))));
    }
    blur::gaussian(&mut data, rect.w as usize, rect.h as usize, radius);
    Coverage {
        rect,
        data: data
            .iter()
            .map(|v| (v + 0.5).clamp(0.0, 255.0) as u8)
            .collect(),
    }
}

fn current(doc: &Document, margin: i32) -> Option<Coverage> {
    let rect = bounds(doc)?.inflate(margin).intersect(doc.canvas());
    let data = doc.selection.as_ref()?.read_rect(rect);
    Some(Coverage { rect, data })
}

/// Softens the edge of the selection. An edge along the side of the canvas
/// stays hard unless `at_bounds`, which softens it as well.
pub fn feather(doc: &mut Document, radius: f32, at_bounds: bool) -> bool {
    let Some(shape) = current(doc, 0) else {
        return false;
    };
    if !at_bounds {
        apply(doc, shape, SelectOp::Replace, radius);
        return true;
    }
    // With nothing beyond the canvas, the blur eats into its sides.
    let canvas = doc.canvas();
    let reach = (radius * 3.0).ceil() as i32 + 1;
    let soft = feathered(&shape, radius, canvas.inflate(reach));
    let rect = soft.rect.intersect(canvas);
    let data = (rect.y..rect.bottom())
        .flat_map(|y| (rect.x..rect.right()).map(move |x| (x, y)))
        .map(|(x, y)| soft.at(x, y))
        .collect();
    apply(doc, Coverage { rect, data }, SelectOp::Replace, 0.0);
    true
}

/// Moves the selection edge outwards by `pixels`, with round corners.
pub fn grow(doc: &mut Document, pixels: u32) -> bool {
    offset(doc, pixels as f32, true)
}

/// Moves the selection edge inwards by `pixels`.
pub fn shrink(doc: &mut Document, pixels: u32) -> bool {
    offset(doc, pixels as f32, false)
}

fn offset(doc: &mut Document, by: f32, outward: bool) -> bool {
    let margin = if outward { by as i32 + 1 } else { 1 };
    let Some(shape) = current(doc, margin) else {
        return false;
    };
    // Growing measures distance to the selection, shrinking to its outside.
    let seeds: Vec<bool> = shape.data.iter().map(|&v| (v >= 128) == outward).collect();
    let distance = distance::distance_to(&seeds, shape.rect.w as usize, shape.rect.h as usize);
    let data = distance
        .iter()
        .map(|&d| {
            let v = if outward { by + 1.0 - d } else { d - by };
            (v.clamp(0.0, 1.0) * 255.0) as u8
        })
        .collect();
    let rect = shape.rect;
    apply(doc, Coverage { rect, data }, SelectOp::Replace, 0.0);
    true
}
