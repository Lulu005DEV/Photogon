//! Perspective Crop on a whole document: every layer is made straight by
//! itself, so that all of them stay layers.

use super::straight::Straight;

use super::layer::{refresh, transform_layer};
use super::mesh_build::perspective_mesh;
use super::perspective::{homography, is_convex, samples, solve, straight_size};
use super::planes::{premultiply, unpremultiply};
use super::{Quad, Quality};
use crate::doc::{Document, LayerId, LayerKind, MAX_EDGE};
use crate::text::FontLibrary;
use crate::tile::Pixels;

/// A smart object keeps its original and is bent. False when it reaches
/// behind the eye and has to become pixels.
fn smart(
    doc: &mut Document,
    id: LayerId,
    how: &Straight,
    quad: &Quad,
    fonts: &mut FontLibrary,
) -> bool {
    let Some(rect) = doc.layer(id).map(|l| l.pixel_bounds()) else {
        return false;
    };
    if rect.is_empty() {
        return true;
    }
    let corners = [
        [rect.x, rect.y],
        [rect.right(), rect.y],
        [rect.right(), rect.bottom()],
        [rect.x, rect.bottom()],
    ];
    if corners
        .iter()
        .any(|c| how.point(c.map(|v| v as f32)).is_none())
    {
        return false;
    }
    let (w, h) = (f64::from(how.size.0), f64::from(how.size.1));
    let to: Quad = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
    let Some(mesh) = perspective_mesh(rect, quad, &to, 33) else {
        return false;
    };
    transform_layer(doc, id, mesh, Quality::Automatic, fonts);
    true
}

/// Makes the area inside `quad` the new canvas, stretched straight. Layers
/// stay apart; text becomes pixels, which the notes say. The selection and
/// the guides do not survive. `None` if the corners do not make a proper
/// four-sided shape.
pub fn perspective_crop(
    doc: &mut Document,
    quad: &Quad,
    fonts: &mut FontLibrary,
) -> Option<Vec<String>> {
    let size = straight_size(quad);
    let limit = MAX_EDGE as i32;
    if !is_convex(quad) || size.0 > limit || size.1 > limit {
        return None;
    }
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let how = Straight {
        from: homography(quad, w, h)?,
        to: solve(quad, &[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)])?,
        size,
        canvas: doc.canvas(),
        sub: samples(quad, size.0, size.1),
    };
    let mut flat = Vec::new();
    let ids: Vec<LayerId> = doc.layers().map(|l| l.id).collect();
    for id in ids {
        one(doc, id, &how, quad, fonts, &mut flat);
    }
    for path in &mut doc.paths {
        if let Some(made) = how.path(path) {
            *path = made;
        }
    }
    for channel in &mut doc.channels {
        channel.plane = how.mask(&channel.plane, (0, 0));
    }
    (doc.width, doc.height) = (size.0 as u32, size.1 as u32);
    doc.fill_background_gaps();
    doc.selection = None;
    doc.extras.marks = Default::default();
    let mut notes = Vec::new();
    if !flat.is_empty() {
        notes.push(format!("these layers became pixels: {}.", flat.join(", ")));
    }
    Some(notes)
}

fn one(
    doc: &mut Document,
    id: LayerId,
    how: &Straight,
    quad: &Quad,
    fonts: &mut FontLibrary,
    flat: &mut Vec<String>,
) {
    let kind = doc.layer(id).map(|l| &l.props.kind);
    if matches!(kind, Some(LayerKind::Smart(_))) && smart(doc, id, how, quad, fonts) {
        return;
    }
    let Some(layer) = doc.layer_mut(id) else {
        return;
    };
    let offset = layer.props.offset;
    // The masks first.
    if let Some(path) = layer.vector_mask_path() {
        match how.path(&path) {
            Some(made) => layer.set_vector_mask_path(made),
            None => {
                layer.bake_vector_mask();
            }
        }
    }
    if let Some(mask) = &layer.mask {
        layer.mask = Some(how.mask(mask, offset));
    }
    if let Some(board) = &mut layer.props.artboard {
        *board = how.board(*board);
    }
    if let LayerKind::Shape(spec) = &layer.props.kind
        && let Some(made) = how.shape(spec, offset)
    {
        layer.props.kind = LayerKind::Shape(Box::new(made));
        // Its vector mask was set as if the layer had not moved.
        let path = layer.vector_mask_path();
        layer.props.offset = (0, 0);
        if let Some(path) = path {
            layer.set_vector_mask_path(path);
        }
        refresh(doc, id, fonts);
        return;
    }
    let name = layer.props.name.clone();
    if matches!(
        layer.props.kind,
        LayerKind::Text(_) | LayerKind::Shape(_) | LayerKind::Smart(_)
    ) {
        flat.push(format!("\"{name}\""));
        doc.rasterize(id);
    }
    doc.on_sheets(|doc| straightened(doc, id, how));
    let Some(layer) = doc.layer_mut(id) else {
        return;
    };
    let path = layer.vector_mask_path();
    layer.props.offset = (0, 0);
    if let Some(path) = path {
        layer.set_vector_mask_path(path);
    }
}

/// Draws a pixel layer anew.
fn straightened(doc: &mut Document, id: LayerId, how: &Straight) {
    let store = doc.store();
    let Some(layer) = doc.layer_mut(id) else {
        return;
    };
    if matches!(layer.props.kind, LayerKind::Raster) {
        let r = how.reach();
        let mut made = Pixels::new(store);
        if !r.is_empty() && !r.intersect(layer.pixel_bounds()).is_empty() {
            let have: Vec<_> = layer.read_canvas(r).into_iter().map(premultiply).collect();
            let px = how.draw(&have, r, [0.0; 4]);
            let px: Vec<_> = px.into_iter().map(unpremultiply).collect();
            made.write_rect(how.whole(), &px);
            made.prune();
        }
        layer.pixels = made;
    }
}
