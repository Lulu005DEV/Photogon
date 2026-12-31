//! Resampling tiled colour and mask planes.

use super::deform::Deform;
use super::resample::Quality;
use crate::depth::Px;
use crate::geom::IRect;
use crate::tile::{Make, Pixels, Plane, Sheet, Whole};

pub fn premultiply(p: Px) -> Px {
    [p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]]
}

pub fn unpremultiply(p: Px) -> Px {
    if p[3] <= 1e-6 {
        return [0.0; 4];
    }
    [p[0] / p[3], p[1] / p[3], p[2] / p[3], p[3]]
}

/// Straight-alpha pixels covering `from`, resampled into a new rectangle.
pub fn transform_pixels(
    data: &[Px],
    from: IRect,
    map: impl Into<Deform>,
    quality: Quality,
) -> (IRect, Vec<Px>) {
    let source: Vec<Px> = data.iter().map(|&p| premultiply(p)).collect();
    let (to, out) = map.into().resample(&source, from, quality);
    (to, out.into_iter().map(unpremultiply).collect())
}

/// A colour plane moved through `map`; `bounds` is the part holding pixels.
pub fn transform_plane(
    plane: &Pixels,
    bounds: IRect,
    map: impl Into<Deform>,
    quality: Quality,
) -> Pixels {
    let map = map.into();
    if let Some(how) = map.affine().and_then(Whole::of) {
        return plane.turned(how, bounds);
    }
    let mut out = Pixels::new(plane.store());
    let sheets = match plane.store().make {
        Make::Inks => &[Sheet::Colors, Sheet::Black][..],
        _ => &[Sheet::Colors],
    };
    for &sheet in sheets {
        let data = plane.read_on(Some(sheet), bounds);
        let (to, data) = transform_pixels(&data, bounds, map.clone(), quality);
        out.look_at(sheet);
        out.write_rect(to, &data);
    }
    out.look_at(Sheet::default());
    out.prune();
    out
}

/// A mask plane moved through `map`. Areas that held the fill value keep it.
pub fn transform_mask(plane: &Plane<u8>, map: impl Into<Deform>, quality: Quality) -> Plane<u8> {
    let fill = plane.fill();
    let bounds = plane.content_bounds();
    if bounds.is_empty() {
        return plane.clone();
    }
    let map = map.into();
    if let Some(how) = map.affine().and_then(Whole::of) {
        return plane.turned(how, bounds);
    }
    // Resample the difference from the fill so the surroundings stay filled.
    let source: Vec<[f32; 1]> = plane
        .read_rect(bounds)
        .iter()
        .map(|&v| [f32::from(v) - f32::from(fill)])
        .collect();
    let (to, data) = map.resample(&source, bounds, quality);
    let values: Vec<u8> = data
        .iter()
        .map(|v| (v[0] + f32::from(fill) + 0.5).clamp(0.0, 255.0) as u8)
        .collect();
    let mut out = Plane::new(fill);
    out.write_rect(to, &values);
    out.prune();
    out
}
