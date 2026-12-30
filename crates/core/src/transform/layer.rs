//! Moving, scaling, rotating and bending layers.

use kurbo::{Affine, Vec2};

use super::carry_masks;
use super::deform::Deform;
use super::planes::{transform_mask, transform_plane};

use super::resample::{Quality, mapped_rect};
use super::selected::transform_selected;
use crate::doc::{Document, LayerId, LayerKind, Matrix};
use crate::geom::IRect;
use crate::select;
use crate::text::{FontLibrary, names};

/// Regenerates the pixels of a text or shape layer from its description.
pub fn refresh(doc: &mut Document, id: LayerId, fonts: &mut FontLibrary) {
    doc.refresh_smart(id);
    let Some(layer) = doc.layer_mut(id) else {
        return;
    };
    let plane = match &mut layer.props.kind {
        LayerKind::Text(spec) => {
            fonts.fit(spec);
            fonts.render(spec)
        }
        LayerKind::Shape(_) => return doc.redraw_shape(id),
        _ => return,
    };
    doc.set_drawn(id, plane);
}

/// The canvas rectangle a layer and everything in it takes up.
pub fn transform_bounds_whole(doc: &Document, id: LayerId) -> Option<IRect> {
    let layer = doc.layer(id)?;
    let rect = match &layer.props.kind {
        LayerKind::Group { children, .. } => children
            .iter()
            .filter_map(|&c| transform_bounds_whole(doc, c))
            .fold(IRect::EMPTY, |all, r| all.union(r)),
        _ => layer.own_box(),
    };
    (!rect.is_empty()).then_some(rect)
}

/// The canvas rectangle a free transform of this layer would act on.
pub fn transform_bounds(doc: &Document, id: LayerId) -> Option<IRect> {
    let layer = doc.layer(id)?;
    let mut rect = match &layer.props.kind {
        LayerKind::Group { children, .. } => children
            .iter()
            .filter_map(|&c| transform_bounds(doc, c))
            .fold(IRect::EMPTY, |all, r| all.union(r)),
        _ => layer.own_box(),
    };
    if matches!(layer.props.kind, LayerKind::Raster)
        && let Some(selected) = select::bounds(doc)
    {
        rect = rect.intersect(selected);
    }
    (!rect.is_empty()).then_some(rect)
}

fn compose(map: Affine, offset: (i32, i32), matrix: Matrix) -> Matrix {
    let shift = Affine::translate(Vec2::new(f64::from(offset.0), f64::from(offset.1)));
    (map * shift * Affine::new(matrix)).as_coeffs()
}

/// Applies `map` (canvas to canvas) to a layer and everything inside it.
/// Text and shape layers stay editable under an affine map; under a mesh they
/// are turned into pixels first, as a mesh cannot be stored in their
/// description. A smart object keeps any bend.
pub fn transform_layer(
    doc: &mut Document,
    id: LayerId,
    map: impl Into<Deform>,
    quality: Quality,
    fonts: &mut FontLibrary,
) {
    let map = map.into();
    let described = doc
        .layer(id)
        .is_some_and(|l| matches!(l.props.kind, LayerKind::Text(_) | LayerKind::Shape(_)));
    let original = doc.source_of(id).map(|s| s.area());
    if described && map.affine().is_none() {
        doc.rasterize(id);
    }
    let Some(layer) = doc.layer_mut(id) else {
        return;
    };
    let offset = layer.props.offset;
    let here = map.shifted(offset.0, offset.1);
    carry_masks(layer, &here, quality);
    match &mut layer.props.kind {
        LayerKind::Group { children, .. } => {
            layer.props.offset = (0, 0);
            if let (Some(board), Some(map)) = (&mut layer.props.artboard, map.affine()) {
                let to = mapped_rect(board.rect(), map);
                (board.x, board.y) = (to.x, to.y);
                (board.w, board.h) = (to.w.max(1) as u32, to.h.max(1) as u32);
            }
            for child in children.clone() {
                transform_layer(doc, child, map.clone(), quality, fonts);
            }
            return;
        }
        LayerKind::Raster => {
            let bounds = layer.pixels.alpha_bounds();
            layer.pixels = transform_plane(&layer.pixels, bounds, here, quality);
        }
        LayerKind::Text(spec) => {
            spec.transform = compose(affine(&map), offset, spec.transform);
            // Setting it in another font would change how it looks.
            if !names::missing(spec).is_empty() {
                let bounds = layer.pixels.alpha_bounds();
                layer.pixels = transform_plane(&layer.pixels, bounds, here, quality);
                layer.props.offset = (0, 0);
                return;
            }
        }
        LayerKind::Shape(spec) => spec.transform = compose(affine(&map), offset, spec.transform),
        LayerKind::Smart(spec) => match &map {
            Deform::Affine(map) => spec.transform = compose(*map, offset, spec.transform),
            Deform::Mesh(mesh) => {
                spec.transform = compose(Affine::IDENTITY, offset, spec.transform);
                spec.bend_by(mesh, original.unwrap_or(IRect::EMPTY));
            }
        },
        // Only its mask has a position.
        LayerKind::Adjustment(_) | LayerKind::Fill(_) => {}
    }
    layer.props.offset = (0, 0);
    refresh(doc, id, fonts);
}

fn affine(map: &Deform) -> Affine {
    map.affine().unwrap_or(Affine::IDENTITY)
}

/// Moves only the outline of the selection, not the pixels under it.
pub fn transform_selection(doc: &mut Document, map: impl Into<Deform>, quality: Quality) -> bool {
    let Some(selection) = &doc.selection else {
        return false;
    };
    doc.selection = Some(transform_mask(selection, map, quality));
    true
}

/// What Free Transform does to several layers at once: raster layers lose
/// and regain only their selected pixels when there is a selection, every
/// other layer moves whole, and the selection moves once at the end.
pub fn free_transform_all(
    doc: &mut Document,
    ids: &[LayerId],
    map: impl Into<Deform>,
    quality: Quality,
    fonts: &mut FontLibrary,
) -> bool {
    let map = map.into();
    let (mut done, mut cut) = (false, false);
    for &id in ids {
        let raster = doc
            .layer(id)
            .is_some_and(|l| matches!(l.props.kind, LayerKind::Raster));
        if raster && doc.selection.is_some() {
            let ok = transform_selected(doc, id, &map, quality, false);
            (done, cut) = (done || ok, cut || ok);
        } else if doc.layer(id).is_some() {
            transform_layer(doc, id, map.clone(), quality, fonts);
            done = true;
        }
    }
    if cut {
        transform_selection(doc, map, quality);
    }
    done
}

/// Transform Again with Alt (Ctrl+Alt+Shift+T): a transformed copy of the
/// selected pixels of each raster layer, which stay where they were too.
/// Needs a selection.
pub fn transform_selected_copy(
    doc: &mut Document,
    ids: &[LayerId],
    map: impl Into<Deform>,
    quality: Quality,
) -> bool {
    if doc.selection.is_none() {
        return false;
    }
    let map = map.into();
    let mut done = false;
    for &id in ids {
        let raster = doc
            .layer(id)
            .is_some_and(|l| matches!(l.props.kind, LayerKind::Raster));
        done |= raster && transform_selected(doc, id, &map, quality, true);
    }
    if done {
        transform_selection(doc, map, quality);
    }
    done
}

/// What Free Transform does: the selection if there is one, else the layer.
pub fn free_transform(
    doc: &mut Document,
    id: LayerId,
    map: impl Into<Deform>,
    quality: Quality,
    fonts: &mut FontLibrary,
) -> bool {
    free_transform_all(doc, &[id], map, quality, fonts)
}
