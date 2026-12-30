//! The whole canvas at working precision, for deep-colour exports.

use rayon::prelude::*;

use super::render_out;
use crate::depth::Px;
use crate::doc::Document;
use crate::tile::{TileCoord, tiles_in};

/// The whole canvas as one row-major image of working pixels, rendered tile
/// by tile in parallel. Nothing is rounded, so 16-bit and HDR values survive.
pub fn flatten_px(doc: &Document) -> Vec<Px> {
    let canvas = doc.canvas();
    let coords: Vec<TileCoord> = tiles_in(canvas).collect();
    let rendered: Vec<_> = coords
        .par_iter()
        .filter_map(|c| {
            let rect = c.rect().intersect(canvas);
            (!rect.is_empty()).then(|| (rect, render_out(doc, rect)))
        })
        .collect();
    let mut out = vec![[0.0f32; 4]; canvas.area()];
    for (rect, pixels) in rendered {
        let w = rect.w as usize;
        for (row, line) in pixels.chunks_exact(w).enumerate() {
            let start = (rect.y as usize + row) * canvas.w as usize + rect.x as usize;
            out[start..start + w].copy_from_slice(line);
        }
    }
    out
}
