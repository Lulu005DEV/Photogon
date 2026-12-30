//! Where the marks of a mask stand on the picture.

use photogon_core::develop::{Mask, Place, Shape};

/// Turns full pixels round the middle of a radial gradient to its own axes.
pub(super) fn own(v: (f32, f32), angle: f32) -> (f32, f32) {
    let (sin, cos) = angle.to_radians().sin_cos();
    (v.0 * cos + v.1 * sin, -v.0 * sin + v.1 * cos)
}

/// A place `(x, y)` along the axes of a radial gradient, in full pixels from
/// its middle.
pub(super) fn out(c: Place, (x, y): (f32, f32), angle: f32, size: (f32, f32)) -> Place {
    let (x, y) = own((x, y), -angle);
    [c[0] + x / size.0, c[1] + y / size.1]
}

/// Where the mark of a mask stands.
pub(super) fn pin(m: &Mask) -> Option<Place> {
    match &m.parts.first()?.shape {
        Shape::Brush(list) => list.first()?.points.first().copied(),
        Shape::Linear { from, to } => Some([(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0]),
        Shape::Radial { center, .. } => Some(*center),
        Shape::Color { .. } | Shape::Luminance(_) | Shape::Found(_) => None,
    }
}

/// The marks to take hold of on the chosen part.
pub(super) fn handles(shape: &Shape, size: (f32, f32)) -> Vec<Place> {
    let long = size.0.max(size.1);
    match shape {
        Shape::Linear { from, to } => vec![*from, *to],
        Shape::Radial {
            center,
            radii,
            angle,
            ..
        } => [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
            .iter()
            .map(|(x, y)| {
                let v = (x * radii[0] * long, y * radii[1] * long);
                out(*center, v, *angle, size)
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `at`, or with Shift the nearest place straight across or up from `from`.
pub(super) fn level(from: Place, at: Place, size: (f32, f32), shift: bool) -> Place {
    let (dx, dy) = ((at[0] - from[0]) * size.0, (at[1] - from[1]) * size.1);
    match (shift, dx.abs() > dy.abs()) {
        (false, _) => at,
        (true, true) => [at[0], from[1]],
        (true, false) => [from[0], at[1]],
    }
}
