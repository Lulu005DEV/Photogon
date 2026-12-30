//! The selection: a greyscale mask over the canvas.

pub(crate) mod apart;
mod clip;
pub mod fill_with;
mod float;
mod modify;
mod outline;
pub mod paste;
pub mod pixels;
mod quick_mask;
mod refine;
mod shapes;
pub mod trace;
mod transform;

pub use float::{Floating, move_selected};
pub use modify::{feather, grow, shrink};
pub use outline::outline;
pub use quick_mask::{bounded, everything, tidy};
pub use refine::{border, grow_by_colour, select_similar, smooth};
pub use shapes::{Coverage, ellipse, fill_path, fill_path_with, polygon, rectangle};
pub use transform::{about_centre, transform_selection};

use serde::{Deserialize, Serialize};

use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::paint::fill::{FloodSettings, flood_mask};
use crate::tile::Plane;

/// How a new shape combines with what is already selected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectOp {
    #[default]
    Replace,
    Add,
    Subtract,
    Intersect,
}

/// The smallest rectangle holding every selected pixel.
pub fn bounds(doc: &Document) -> Option<IRect> {
    let rect = doc.selection.as_ref()?.bounds_where(|&v| v > 0);
    (!rect.is_empty()).then_some(rect)
}

/// Stores a plane as the selection, or none if it selects nothing.
fn store(doc: &mut Document, mut plane: Plane<u8>) {
    plane.prune();
    let any = !plane.bounds_where(|&v| v > 0).is_empty();
    doc.selection = any.then_some(plane);
}

pub fn apply(doc: &mut Document, shape: Coverage, op: SelectOp, feather_radius: f32) {
    let shape = if feather_radius > 0.0 {
        modify::feathered(&shape, feather_radius, doc.canvas())
    } else {
        shape
    };
    let had = bounds(doc);
    if had.is_none() && matches!(op, SelectOp::Subtract | SelectOp::Intersect) {
        return;
    }
    let region = had
        .map_or(shape.rect, |r| r.union(shape.rect))
        .intersect(doc.canvas());
    let mut plane = match (op, &doc.selection) {
        (SelectOp::Replace, _) | (_, None) => Plane::new(0),
        (_, Some(current)) => current.clone(),
    };
    plane.update_rect(region, |x, y, old| {
        let new = shape.at(x, y);
        match op {
            SelectOp::Replace => new,
            SelectOp::Add => old.max(new),
            SelectOp::Subtract => ((u16::from(old) * u16::from(255 - new) + 127) / 255) as u8,
            SelectOp::Intersect => old.min(new),
        }
    });
    store(doc, plane);
}

pub fn select_all(doc: &mut Document) {
    let canvas = doc.canvas();
    apply(doc, rectangle(canvas, canvas), SelectOp::Replace, 0.0);
}

pub fn deselect(doc: &mut Document) {
    doc.selection = None;
}

pub fn invert(doc: &mut Document) {
    let canvas = doc.canvas();
    let mut plane = doc.selection.clone().unwrap_or_else(|| Plane::new(0));
    plane.update_rect(canvas, |_, _, v| 255 - v);
    store(doc, plane);
}

/// Selects wherever the active layer has pixels, by their opacity.
pub fn from_layer_alpha(doc: &mut Document) -> bool {
    match doc.active {
        Some(id) => load_layer(doc, id, SelectOp::Replace),
        None => false,
    }
}

/// Selects (or adds to, subtracts from, intersects with the selection) the
/// pixels of layer `id`, by their opacity.
pub fn load_layer(doc: &mut Document, id: LayerId, op: SelectOp) -> bool {
    let canvas = doc.canvas();
    let Some(layer) = doc.layer(id) else {
        return false;
    };
    let data = doc
        .own_pixels(layer, canvas)
        .iter()
        .map(|p| (p[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
        .collect();
    apply(doc, Coverage { rect: canvas, data }, op, 0.0);
    true
}

/// The same with the pixel mask of layer `id`, as its settings shape it.
pub fn load_mask(doc: &mut Document, id: LayerId, op: SelectOp) -> bool {
    let canvas = doc.canvas();
    let Some(data) = doc
        .layer(id)
        .and_then(|l| l.mask_values(Some(canvas), canvas))
    else {
        return false;
    };
    apply(doc, Coverage { rect: canvas, data }, op, 0.0);
    true
}

/// The same with the vector mask of layer `id`.
pub fn load_vector_mask(doc: &mut Document, id: LayerId, op: SelectOp) -> bool {
    let canvas = doc.canvas();
    let Some(data) = doc.layer(id).and_then(|l| {
        let (dx, dy) = l.props.offset;
        let mask = l.props.vector_mask.as_ref()?;
        Some(mask.coverage(canvas.translate(-dx, -dy)))
    }) else {
        return false;
    };
    apply(doc, Coverage { rect: canvas, data }, op, 0.0);
    true
}

/// Magic wand: selects pixels similar to the one at `seed`.
pub fn wand(
    doc: &mut Document,
    seed: (i32, i32),
    settings: FloodSettings,
    op: SelectOp,
    feather_radius: f32,
) -> bool {
    let Some(data) = flood_mask(doc, seed, settings) else {
        return false;
    };
    let rect = doc.canvas();
    apply(doc, Coverage { rect, data }, op, feather_radius);
    true
}
