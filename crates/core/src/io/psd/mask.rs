//! Layer masks on both sides of the PSD boundary.
//!
//! PSD keeps a rectangle of mask values in canvas space plus the value used
//! everywhere else, which matches a plane's tiles and fill.

use super::raw::{Raw, RawLayer, picture};
use crate::doc::Layer;
use crate::geom::IRect;
use crate::tile::{Plane, TILE};

/// The canvas rectangle outside which the mask equals its fill.
pub fn extent(layer: &Layer, mask: &Plane<u8>) -> IRect {
    let fill = mask.fill();
    let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for coord in mask.coords() {
        let Some(tile) = mask.tile(coord) else {
            continue;
        };
        let origin = coord.rect();
        for (i, &v) in tile.iter().enumerate() {
            if v != fill {
                let x = origin.x + (i % TILE as usize) as i32;
                let y = origin.y + (i / TILE as usize) as i32;
                left = left.min(x);
                top = top.min(y);
                right = right.max(x + 1);
                bottom = bottom.max(y + 1);
            }
        }
    }
    if right <= left {
        return IRect::new(0, 0, 0, 0);
    }
    let (dx, dy) = layer.props.offset;
    IRect::new(left + dx, top + dy, right - left, bottom - top)
}

/// Gives the layer (offset still zero) the mask in its record. `vector` says
/// whether it has a vector mask as well, which Photoshop may have drawn into
/// a pixel mask of its own.
pub fn from_psd(raw: &Raw, record: &RawLayer, vector: bool, layer: &mut Layer) {
    let user = record.real.as_ref().zip(record.channel(-3));
    let drawn = record.mask.as_ref();
    let own = user.or_else(|| {
        let mask = drawn.filter(|m| !(vector && m.rendered()))?;
        Some((mask, record.channel(-2).unwrap_or_default()))
    });
    let Some((mask, data)) = own else {
        return;
    };
    let at = (record.rect[1], record.rect[0]);
    layer.mask = Some(picture::mask(raw, data, mask, at));
    layer.props.mask_disabled = mask.off();
    layer.props.mask_density = record.softness[0].unwrap_or(1.0) as f32;
    let feather = record.softness[1].filter(|f| f.is_finite()).unwrap_or(0.0);
    layer.props.mask_feather = (feather as f32).clamp(0.0, crate::doc::MAX_FEATHER);
}
