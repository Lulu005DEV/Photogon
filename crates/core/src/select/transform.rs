//! Transform Selection: scale, rotate and move the selection edge itself.

use kurbo::Affine;

use super::{bounds, store};
use crate::doc::Document;
use crate::transform::{Quality, transform_mask};

/// Moves the selection through `map`, expressed about the canvas origin.
pub fn transform_selection(doc: &mut Document, map: Affine) -> bool {
    let Some(plane) = doc.selection.as_ref() else {
        return false;
    };
    let moved = transform_mask(plane, map, Quality::Final);
    store(doc, moved);
    true
}

/// Scale (in percent), rotation (degrees) and offset about the selection's
/// centre, as one transform.
pub fn about_centre(
    doc: &Document,
    scale: (f64, f64),
    degrees: f64,
    offset: (f64, f64),
) -> Option<Affine> {
    let rect = bounds(doc)?;
    let centre = (
        f64::from(rect.x) + f64::from(rect.w) / 2.0,
        f64::from(rect.y) + f64::from(rect.h) / 2.0,
    );
    Some(
        Affine::translate((centre.0 + offset.0, centre.1 + offset.1))
            * Affine::rotate(degrees.to_radians())
            * Affine::scale_non_uniform(scale.0 / 100.0, scale.1 / 100.0)
            * Affine::translate((-centre.0, -centre.1)),
    )
}
