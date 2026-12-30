//! Where a dragged shape goes and how big it gets.

use photogon_core::doc::ShapeSpec;

use super::shape_options::{ShapeOptions, Sizing};
use super::{Pointer, Tool, fill};
use crate::app::PhotogonApp;

/// The width over the height a drag keeps with Shift.
pub(super) fn natural_ratio(app: &PhotogonApp) -> f32 {
    let o = &app.tools.options.shape;
    match app.tools.current {
        Tool::CustomShape => app
            .shapes
            .find(&o.custom)
            .map_or(1.0, |s| s.aspect.max(0.05)),
        _ => 1.0,
    }
}

/// The box from `anchor` to `to` after Shift, Alt and the size options.
pub(super) fn boxed(o: &ShapeOptions, anchor: (f32, f32), p: Pointer, natural: f32) -> [f32; 4] {
    let (mut w, mut h) = (p.x - anchor.0, p.y - anchor.1);
    let keep = match o.sizing {
        Sizing::Proportional => Some((o.ratio[0] / o.ratio[1].max(0.01)).max(0.01)),
        Sizing::Square => Some(1.0),
        _ => p.shift.then_some(natural),
    };
    if o.sizing == Sizing::Fixed {
        return [p.x, p.y, o.fixed[0].max(1.0), o.fixed[1].max(1.0)];
    }
    if let Some(ratio) = keep {
        let side = w.abs().max(h.abs() * ratio);
        (w, h) = (side.copysign(w), (side / ratio).copysign(h));
    }
    let (mut x, mut y) = anchor;
    if p.alt != o.from_center {
        (x, y, w, h) = (x - w, y - h, w * 2.0, h * 2.0);
    }
    [x.min(x + w), y.min(y + h), w.abs(), h.abs()]
}

/// Size and position for a drag from `anchor` to `p`.
pub(super) fn place(
    o: &ShapeOptions,
    spec: &mut ShapeSpec,
    anchor: (f32, f32),
    p: Pointer,
    natural: f32,
) {
    let [mut x, mut y, mut w, mut h];
    if spec.is_line() {
        let to = fill::constrain(anchor, (p.x, p.y), p.shift);
        [x, y] = [anchor.0, anchor.1];
        [w, h] = [to.0 - x, to.1 - y];
        if p.alt {
            [x, y, w, h] = [x - w, y - h, w * 2.0, h * 2.0];
        }
    } else {
        [x, y, w, h] = boxed(o, anchor, p, natural);
        if o.align_edges {
            let (right, bottom) = ((x + w).round(), (y + h).round());
            (x, y) = (x.round(), y.round());
            (w, h) = (right - x, bottom - y);
        }
    }
    spec.width = w;
    spec.height = h;
    spec.transform = [1.0, 0.0, 0.0, 1.0, f64::from(x), f64::from(y)];
}
