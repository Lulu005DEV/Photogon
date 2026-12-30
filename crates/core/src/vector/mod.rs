//! Turning vector paths into layer pixels.

mod arrow;
pub mod combine;
pub(crate) mod convert;
mod coverage;
mod crisp;
pub mod custom;
mod drawn;
pub mod live;
mod look;
mod outline;
mod parts;
pub mod path_ops;
pub mod pen;
mod scan;
mod seam;
mod shape;

pub use convert::{bez_of, bez_of_path, commands_of, path_of_shape, pen_of};
pub use drawn::drawn_shape;
pub use look::{Look, paint, paint_look};
pub(crate) use outline::{commands_into, oval};
pub use parts::parts;
pub(crate) use scan::coverage as coverage_of;
pub use shape::{render_shape, render_shape_in, shape_path};

use tiny_skia::{Paint, Path, Pixmap, Transform};

use crate::color::Rgba8;
use crate::doc::{AntiAlias, Matrix};
use crate::geom::IRect;
use crate::tile::Plane;

/// Rendered vectors are clipped to this distance from the canvas origin.
const LIMIT: f32 = 8_000.0;

pub fn to_skia(m: Matrix) -> Transform {
    let [a, b, c, d, e, f] = m.map(|v| v as f32);
    Transform::from_row(a, b, c, d, e, f)
}

pub(super) fn paint_of(color: Rgba8) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color_rgba8(color[0], color[1], color[2], color[3]);
    paint
}

/// The whole-pixel rectangle that holds `bounds` grown by `spread`.
pub(super) fn pixel_rect(bounds: tiny_skia::Rect, spread: f32) -> IRect {
    IRect::from_corners(
        (bounds.left() - spread).clamp(-LIMIT, LIMIT).floor() as i32,
        (bounds.top() - spread).clamp(-LIMIT, LIMIT).floor() as i32,
        (bounds.right() + spread).clamp(-LIMIT, LIMIT).ceil() as i32,
        (bounds.bottom() + spread).clamp(-LIMIT, LIMIT).ceil() as i32,
    )
}

/// A plane holding the pixels of `map`, which covers `rect`.
pub(super) fn plane_of(map: &Pixmap, rect: IRect) -> Plane<Rgba8> {
    let data: Vec<Rgba8> = map
        .pixels()
        .iter()
        .map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    let mut out = Plane::new([0; 4]);
    out.write_rect(rect, &data);
    out.prune();
    out
}

/// Fills the letters of a text, a path for each of its colors, onto one
/// transparent plane.
pub fn paint_all(parts: &[(Path, Rgba8)], smoothing: AntiAlias) -> Plane<Rgba8> {
    let Some(bounds) = parts
        .iter()
        .map(|(p, _)| p.bounds())
        .reduce(|a, b| a.join(&b).unwrap_or(a))
    else {
        return Plane::new([0; 4]);
    };
    let rect = pixel_rect(bounds, 2.0);
    let Some(mut map) = Pixmap::new(rect.w.max(0) as u32, rect.h.max(0) as u32) else {
        return Plane::new([0; 4]);
    };
    for (path, color) in parts {
        coverage::fill(&mut map, rect, path, *color, smoothing);
    }
    plane_of(&map, rect)
}
