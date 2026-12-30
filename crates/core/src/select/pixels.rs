//! Editing pixels through the selection: clear, fill, copy and paste.

use super::apart::{Side, apart, over_what_is_left};
use super::bounds;
pub use super::clip::Clip;
use crate::color::Rgba8;
use crate::depth::Px;
use crate::doc::{Document, Layer, LayerId};
use crate::geom::IRect;
use crate::paint::{blend_pixel, can_paint, selection_weights};
use crate::tile::InkPx;

/// `f` gets the paint in the picture's own values.
fn edit(doc: &mut Document, id: LayerId, paint: Rgba8, f: impl Fn(Px, Px, f32) -> Px) -> bool {
    can_paint(doc, id) && doc.on_sheets(|doc| edit_sheet(doc, id, paint, &f))
}

fn edit_sheet(
    doc: &mut Document,
    id: LayerId,
    paint: Rgba8,
    f: impl Fn(Px, Px, f32) -> Px,
) -> bool {
    let paint = doc.own().color(paint);
    let rect = bounds(doc).unwrap_or_else(|| doc.canvas());
    let weights = selection_weights(doc, rect);
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    let mut pixels = layer.read_canvas(rect);
    for (p, w) in pixels.iter_mut().zip(weights) {
        *p = f(*p, paint, f32::from(w) / 255.0);
    }
    layer.write_painted(rect, &pixels);
    true
}

/// Makes the selected pixels transparent; on the Background layer they take
/// the paper colour instead, as in Photoshop.
///
/// Pixels on the edge of an object lose all of its color and none of what is
/// behind.
pub fn clear(doc: &mut Document, id: LayerId) -> bool {
    if doc.selection.is_none() || !can_paint(doc, id) {
        return false;
    }
    over_what_is_left(doc, id, |doc| {
        if doc.is_background(id) {
            return edit(doc, id, doc.paper, blend_pixel);
        }
        edit(doc, id, doc.paper, |p, _, amount| {
            [p[0], p[1], p[2], p[3] * (1.0 - amount)]
        })
    })
}

/// Fills the selection (or the whole canvas) with a colour.
pub fn fill(doc: &mut Document, id: LayerId, color: Rgba8) -> bool {
    if color[3] < 255 {
        return edit(doc, id, color, blend_pixel);
    }
    over_what_is_left(doc, id, |doc| edit(doc, id, color, blend_pixel))
}

/// Where the active layer has pixels, inside the selection if there is one.
pub(crate) fn picked(doc: &Document) -> Option<IRect> {
    let content = doc.active_layer()?.pixel_bounds();
    let rect = match bounds(doc) {
        Some(selected) => selected.intersect(content),
        None => content,
    };
    (!rect.is_empty()).then_some(rect)
}

/// The selected part of the active layer in the numbers now in view.
pub(crate) fn lifted(doc: &Document) -> Option<(IRect, Vec<Px>)> {
    let rect = picked(doc)?;
    let mut data = doc.active_layer()?.read_canvas(rect);
    for (p, w) in data.iter_mut().zip(selection_weights(doc, rect)) {
        p[3] *= f32::from(w) / 255.0;
    }
    Some((rect, data))
}

/// The selected part of the active layer, or all of it without a selection.
pub fn copy(doc: &Document) -> Option<Clip> {
    let rect = picked(doc)?;
    Some(Clip::of(doc, rect, taken(doc, doc.active?, rect)))
}

/// What the selection takes of layer `id` in `rect`, with all its numbers.
pub(crate) fn taken(doc: &Document, id: LayerId, rect: IRect) -> Vec<InkPx> {
    let split = apart(doc, id, Side::Taken);
    let doc = split.as_ref().unwrap_or(doc);
    let Some(layer) = doc.layer(id) else {
        return Vec::new();
    };
    let mut px = layer.read_whole(rect);
    for (p, w) in px.iter_mut().zip(selection_weights(doc, rect)) {
        p[3] *= f32::from(w) / 255.0;
    }
    px
}

/// Adds the clip as a new layer above the active one.
pub fn paste(doc: &mut Document, clip: &Clip, name: &str) -> LayerId {
    let name = doc.unique_name(name);
    let mut layer = Layer::raster(doc.allocate_id(), name);
    layer.pixels = clip.stored(doc);
    doc.insert_above_active(layer)
}
