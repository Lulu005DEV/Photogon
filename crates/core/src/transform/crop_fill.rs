//! Filling the new areas of a crop with texture from the picture (basic).

use crate::doc::Document;
use crate::geom::IRect;
use crate::paint::{Inpaint, can_paint, inpaint};
use crate::tile::Plane;

/// Square pieces of the new area that are filled one at a time.
const BLOCK: i32 = 384;
/// How far past a piece the filler looks (half of what it can hold).
const MARGIN: i32 = 168;

/// The pieces of `hole` that have anything in them.
fn pieces(hole: &Plane<u8>) -> Vec<IRect> {
    let bounds = hole.content_bounds();
    let mut out = Vec::new();
    for y in (bounds.y..bounds.bottom()).step_by(BLOCK as usize) {
        for x in (bounds.x..bounds.right()).step_by(BLOCK as usize) {
            let piece = IRect::new(x, y, BLOCK, BLOCK).intersect(bounds);
            if hole.read_rect(piece).iter().any(|&v| v > 0) {
                out.push(piece);
            }
        }
    }
    out
}

/// How much of the neighbourhood of `piece` is not waiting to be filled.
fn known(left: &Plane<u8>, piece: IRect, canvas: IRect) -> f32 {
    let around = piece.inflate(MARGIN).intersect(canvas);
    let data = left.read_rect(around);
    data.iter().filter(|&&v| v == 0).count() as f32 / data.len().max(1) as f32
}

/// Fills `hole` (canvas space) on the lowest layer that can be painted, a
/// piece at a time, starting where most of the picture is known.
pub(super) fn fill_new_area(doc: &mut Document, hole: &Plane<u8>, grow: i32) {
    let Some(id) = doc.root().iter().copied().find(|&id| can_paint(doc, id)) else {
        return;
    };
    let canvas = doc.canvas();
    let how = Inpaint {
        grow,
        ..Inpaint::REMOVE
    };
    // The selection must not hold the fill back.
    let selection = doc.selection.take();
    let mut left = hole.clone();
    let mut todo = pieces(hole);
    while !todo.is_empty() {
        let best = (0..todo.len())
            .max_by(|&a, &b| {
                known(&left, todo[a], canvas).total_cmp(&known(&left, todo[b], canvas))
            })
            .unwrap_or(0);
        let piece = todo.swap_remove(best);
        let mut part = Plane::new(0u8);
        part.write_rect(piece, &left.read_rect(piece));
        inpaint(doc, id, &part, &how, 1.0);
        left.write_rect(piece, &vec![0; piece.area()]);
    }
    doc.selection = selection;
}
