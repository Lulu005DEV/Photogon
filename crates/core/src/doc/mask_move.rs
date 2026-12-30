//! Giving a layer a ready-made mask, and moving a mask between layers.

use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::tile::Plane;
use crate::transform::shift_plane;

/// Makes `data`, coverage over canvas `rect`, the layer's mask. Anything the
/// layer had as a mask is replaced; outside `rect` the mask hides the layer.
pub fn set_mask(doc: &mut Document, id: LayerId, rect: IRect, data: &[u8]) -> bool {
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    if data.len() != rect.area() {
        return false;
    }
    let (dx, dy) = layer.props.offset;
    let mut plane = Plane::new(0);
    plane.write_rect(rect.translate(-dx, -dy), data);
    plane.prune();
    layer.mask = Some(plane);
    layer.props.mask_disabled = false;
    layer.props.mask_density = 1.0;
    layer.props.mask_feather = 0.0;
    layer.props.mask_unlinked = false;
    true
}

/// Moves the mask of `from` onto `to` (or copies it), keeping it where it
/// lies on the canvas. A mask `to` already had is replaced. False if `from`
/// has no mask, or the two are the same layer.
pub fn move_mask(doc: &mut Document, from: LayerId, to: LayerId, copy: bool) -> bool {
    if from == to || doc.layer(to).is_none() {
        return false;
    }
    let Some(source) = doc.layer(from) else {
        return false;
    };
    let Some(mask) = source.mask.clone() else {
        return false;
    };
    let (sx, sy) = source.props.offset;
    let (density, feather, disabled) = (
        source.props.mask_density,
        source.props.mask_feather,
        source.props.mask_disabled,
    );
    if !copy && let Some(layer) = doc.layer_mut(from) {
        layer.mask = None;
        layer.props.mask_unlinked = false;
    }
    let Some(target) = doc.layer_mut(to) else {
        return false;
    };
    let (tx, ty) = target.props.offset;
    target.mask = Some(shift_plane(&mask, sx - tx, sy - ty));
    target.props.mask_density = density;
    target.props.mask_feather = feather;
    target.props.mask_disabled = disabled;
    target.props.mask_unlinked = false;
    true
}
