//! Layer masks. A mask holds coverage (255 shows the layer) in the layer's own
//! coordinates, so it moves with the layer.

#[path = "mask_move.rs"]
mod moving;

pub use moving::{move_mask, set_mask};

use super::mask_soft::{feathered, thinned};
use super::{Document, LayerId, LayerKind};
use crate::geom::IRect;
use crate::tile::Plane;
use crate::transform::shift_plane;

/// How a new mask starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskStart {
    RevealAll,
    HideAll,
    RevealSelection,
    HideSelection,
}

impl super::Layer {
    /// Coverage over canvas `rect` of the pixel mask and the vector mask,
    /// whichever are present and switched on.
    pub fn mask_coverage(&self, rect: IRect) -> Option<Vec<u8>> {
        self.mask_on(None, rect)
    }

    /// `mask_coverage` on a canvas, where a feathered mask stays whole along
    /// the edges.
    pub fn mask_on(&self, canvas: Option<IRect>, rect: IRect) -> Option<Vec<u8>> {
        let pixels = if self.props.mask_disabled {
            None
        } else {
            self.mask_values(canvas, rect)
        };
        let (dx, dy) = self.props.offset;
        let vector = self.props.vector_mask.as_ref().filter(|v| !v.disabled);
        let vector = vector.map(|v| v.values(rect.translate(-dx, -dy)));
        match (pixels, vector) {
            (Some(mut a), Some(b)) => {
                for (a, b) in a.iter_mut().zip(b) {
                    *a = ((u16::from(*a) * u16::from(b) + 127) / 255) as u8;
                }
                Some(a)
            }
            (a, b) => a.or(b),
        }
    }

    /// Coverage over canvas `rect` as the mask controls shape it (feather,
    /// then density), whether or not the mask is switched on.
    pub fn mask_values(&self, canvas: Option<IRect>, rect: IRect) -> Option<Vec<u8>> {
        let mask = self.mask.as_ref()?;
        let (dx, dy) = self.props.offset;
        let edge = canvas.map(|c| c.translate(-dx, -dy));
        let read = |r| mask.read_rect(r);
        let local = rect.translate(-dx, -dy);
        let mut data = feathered(local, self.props.mask_feather, edge, read);
        thinned(&mut data, self.props.mask_density);
        Some(data)
    }
}

pub(super) fn inverted(plane: &Plane<u8>) -> Plane<u8> {
    let mut out = Plane::new(255 - plane.fill());
    for coord in plane.coords() {
        if let Some(tile) = plane.tile(coord) {
            for (to, from) in out.tile_mut(coord).iter_mut().zip(tile.iter()) {
                *to = 255 - from;
            }
        }
    }
    out
}

/// Gives a layer a mask. False if it has one already, or a selection is needed
/// and there is none.
pub fn add_mask(doc: &mut Document, id: LayerId, start: MaskStart) -> bool {
    // The Background cannot have a mask: it becomes "Layer 0" first, as in
    // Photoshop.
    if doc.is_background(id) {
        doc.layer_from_background("Layer 0");
    }
    let selection = doc.selection.clone();
    let Some(layer) = doc.layer_mut(id).filter(|l| l.mask.is_none()) else {
        return false;
    };
    let (dx, dy) = layer.props.offset;
    let local = || selection.map(|s| shift_plane(&s, -dx, -dy));
    let mask = match start {
        MaskStart::RevealAll => Some(Plane::new(255)),
        MaskStart::HideAll => Some(Plane::new(0)),
        MaskStart::RevealSelection => local(),
        MaskStart::HideSelection => local().map(|s| inverted(&s)),
    };
    let added = mask.is_some();
    layer.mask = mask;
    layer.props.mask_disabled = false;
    added
}

pub fn remove_mask(doc: &mut Document, id: LayerId) -> bool {
    doc.layer_mut(id).is_some_and(|l| l.mask.take().is_some())
}

/// Inverts the mask that painting on the layer's mask would change.
pub fn invert_mask(doc: &mut Document, id: LayerId) -> bool {
    let canvas = doc.canvas();
    let Some(mask) = doc.layer_mut(id).and_then(|l| l.edited_mask_mut()) else {
        return false;
    };
    *mask = inverted(mask);
    doc.mask_painted(id, canvas);
    true
}

/// Burns the mask into a pixel layer's alpha and removes it.
pub fn apply_mask(doc: &mut Document, id: LayerId) -> bool {
    let canvas = Some(doc.canvas());
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    if !matches!(layer.props.kind, LayerKind::Raster) || layer.mask.is_none() {
        return false;
    }
    let bounds = layer.pixels.alpha_bounds();
    let (dx, dy) = layer.props.offset;
    let Some(values) = layer.mask_values(canvas, bounds.translate(dx, dy)) else {
        return false;
    };
    layer.mask = None;
    let mut pixels = layer.pixels.read_inks(bounds);
    for (p, v) in pixels.iter_mut().zip(values) {
        p[3] *= f32::from(v) / 255.0;
    }
    layer.pixels.write_inks(bounds, &pixels);
    layer.pixels.prune();
    true
}
