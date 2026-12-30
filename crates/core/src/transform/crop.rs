//! Crop (and canvas extension, which is a crop larger than the canvas).

use crate::doc::{Document, MAX_EDGE};
use crate::geom::IRect;
use crate::tile::{Plane, Texel};

/// Moves the content of a canvas-space plane.
pub fn shift_plane<P: Texel>(plane: &Plane<P>, dx: i32, dy: i32) -> Plane<P> {
    let bounds = plane.content_bounds();
    let mut out = Plane::new(plane.fill());
    out.write_rect(bounds.translate(dx, dy), &plane.read_rect(bounds));
    out
}

/// Discards the pixels of every layer that lie outside `keep`, which is in
/// canvas coordinates.
pub(super) fn delete_outside(doc: &mut Document, keep: IRect) {
    let ids: Vec<_> = doc.layers().map(|l| l.id).collect();
    for id in ids {
        if let Some(layer) = doc.layer_mut(id) {
            let (ox, oy) = layer.props.offset;
            layer.pixels.trim(keep.translate(-ox, -oy));
        }
    }
}

/// Makes `rect` (in current canvas coordinates) the new canvas.
pub fn crop(doc: &mut Document, rect: IRect, delete_outside: bool) -> bool {
    let limit = MAX_EDGE as i32;
    if rect.is_empty() || rect.w > limit || rect.h > limit || rect == doc.canvas() {
        return false;
    }
    if delete_outside {
        self::delete_outside(doc, rect);
    }
    let ids: Vec<_> = doc.layers().map(|l| l.id).collect();
    for id in ids {
        if let Some(layer) = doc.layer_mut(id) {
            let (ox, oy) = layer.props.offset;
            layer.props.offset = (ox - rect.x, oy - rect.y);
            if let Some(board) = &mut layer.props.artboard {
                (board.x, board.y) = (board.x - rect.x, board.y - rect.y);
            }
        }
    }
    if let Some(selection) = &doc.selection {
        let mut shifted = shift_plane(selection, -rect.x, -rect.y);
        shifted.trim(IRect::new(0, 0, rect.w, rect.h));
        doc.selection = (!shifted.content_bounds().is_empty()).then_some(shifted);
    }
    if (rect.x, rect.y) != (0, 0) {
        for channel in &mut doc.channels {
            channel.plane = shift_plane(&channel.plane, -rect.x, -rect.y);
        }
    }
    let (dx, dy) = (rect.x as f32, rect.y as f32);
    for path in &mut doc.paths {
        path.map(|[x, y]| [x - dx, y - dy]);
    }
    doc.width = rect.w as u32;
    doc.height = rect.h as u32;
    doc.extras.marks.map(kurbo::Affine::translate((
        -f64::from(rect.x),
        -f64::from(rect.y),
    )));
    doc.extras.marks.clip(doc.canvas());
    doc.fill_background_gaps();
    true
}
