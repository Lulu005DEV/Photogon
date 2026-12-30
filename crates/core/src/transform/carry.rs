//! What goes along with a layer when it is transformed: its masks, and the
//! frame round it.

use super::crop::shift_plane;
use super::deform::Deform;
use super::planes::transform_mask;
use super::resample::Quality;
use crate::doc::{Layer, LayerKind};

/// Takes the masks of a layer along when it is changed by `map`, which is
/// from its own coordinates to the canvas.
pub(crate) fn carry_masks(layer: &mut Layer, map: &Deform, quality: Quality) {
    if map.affine().is_none() {
        layer.bake_vector_mask();
    }
    let (dx, dy) = layer.props.offset;
    if let Some(mask) = &layer.mask {
        // An unlinked mask keeps its place on the canvas; only the layer moves.
        layer.mask = Some(if layer.props.mask_unlinked {
            shift_plane(mask, dx, dy)
        } else {
            transform_mask(mask, map.clone(), quality)
        });
    }
    // A path cannot follow a mesh; it becomes part of the pixel mask above.
    if let Some(map) = map.affine() {
        layer.map_vector_mask(map);
    }
    if let LayerKind::Smart(spec) = &mut layer.props.kind {
        if let Some(plane) = &spec.filter_mask.plane {
            spec.filter_mask.plane = Some(transform_mask(plane, map.clone(), quality));
        }
        if let Some(frame) = &mut spec.frame {
            frame.map(map);
        }
    }
}
