//! The paragraph box while its text is edited: eight handles resize it (the
//! text wraps again at its own size), and dragging just outside a corner
//! turns it.

use egui::{CursorIcon, Pos2, pos2};
use kurbo::{Affine, Point};
use photogon_core::LayerId;
use photogon_core::doc::TextSpec;
use photogon_core::text::Area;

use super::{editing, hit::to_canvas, update_text};
use crate::app::PhotogonApp;

/// Screen points around a handle that take hold of it.
const REACH: f32 = 7.0;
/// Screen points outside a corner where a drag turns the box.
const TURN: f32 = 26.0;
/// The smallest box, in text space.
const LEAST: f32 = 8.0;

/// A handle: -1, 0 or 1 across and down.
type Grip = (i8, i8);

const GRIPS: [Grip; 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
];

#[derive(Clone, Copy)]
pub(super) enum Hold {
    Grip(Grip),
    /// Turning, from this angle about the middle of the box.
    Turn(f64),
}

/// A change being dragged: what is held, and the text before it.
#[derive(Clone)]
pub(super) struct Reshape {
    hold: Hold,
    before: TextSpec,
    area: Area,
    map: Affine,
}

fn spot(a: &Area, (gx, gy): Grip) -> Point {
    let mix = |lo: f32, hi: f32, g: i8| f64::from(lo + (hi - lo) * (f32::from(g) + 1.0) / 2.0);
    Point::new(mix(a.x0, a.x1, gx), mix(a.y0, a.y1, gy))
}

/// Where the handles are on the canvas, if the text has a box.
pub(super) fn grips(app: &PhotogonApp) -> Option<Vec<(Grip, Pos2)>> {
    let (_, layer, spec) = editing(app)?;
    let width = spec.box_width.filter(|_| !spec.vertical)?;
    let area = app.tools.text.as_ref()?.layout()?.frame(spec);
    let map = to_canvas(layer, spec);
    let at = |g: Grip| {
        let p = map * spot(&area, g);
        (g, pos2(p.x as f32, p.y as f32))
    };
    (width > 0.0).then(|| GRIPS.map(at).to_vec())
}

/// What a press at canvas point `p` takes hold of.
pub(super) fn hold(app: &PhotogonApp, p: Pos2) -> Option<Reshape> {
    let scale = app.tab()?.view.scale().max(0.001);
    let (_, layer, spec) = editing(app)?;
    let area = app.tools.text.as_ref()?.layout()?.frame(spec);
    let map = to_canvas(layer, spec);
    let near = |reach: f32, corners: bool| {
        grips(app)?
            .into_iter()
            .filter(|(g, _)| !corners || (g.0 != 0 && g.1 != 0))
            .find(|(_, at)| at.distance(p) * scale <= reach)
    };
    let hold = if let Some((g, _)) = near(REACH, false) {
        Hold::Grip(g)
    } else {
        near(TURN, true)?;
        let (lx, ly) = super::hit::to_layout(layer, spec, p.x, p.y);
        if (area.x0..=area.x1).contains(&lx) && (area.y0..=area.y1).contains(&ly) {
            return None;
        }
        Hold::Turn(angle(map * spot(&area, (0, 0)), p))
    };
    Some(Reshape {
        hold,
        before: spec.clone(),
        area,
        map,
    })
}

fn angle(middle: Point, p: Pos2) -> f64 {
    (f64::from(p.y) - middle.y).atan2(f64::from(p.x) - middle.x)
}

/// Follows the pointer to canvas point `p`.
pub(super) fn drag(app: &mut PhotogonApp, id: LayerId, r: &Reshape, p: Pos2, shift: bool) {
    let mut spec = r.before.clone();
    match r.hold {
        Hold::Grip(g) => {
            if r.map.determinant().abs() < 1e-9 {
                return;
            }
            let at = r.map.inverse() * Point::new(f64::from(p.x), f64::from(p.y));
            resize(&mut spec, r.area, g, (at.x as f32, at.y as f32));
        }
        Hold::Turn(from) => {
            let middle = r.map * spot(&r.area, (0, 0));
            let mut by = angle(middle, p) - from;
            if shift {
                let step = std::f64::consts::PI / 12.0;
                by = (by / step).round() * step;
            }
            // About the middle, in the layer's own space.
            let own = Affine::new(r.before.transform) * spot(&r.area, (0, 0));
            let turned = Affine::rotate_about(by, own) * Affine::new(r.before.transform);
            spec.transform = turned.as_coeffs();
        }
    }
    let (box_width, span, transform) = (spec.box_width, spec.box_span, spec.transform);
    update_text(app, id, |s| {
        (s.box_width, s.box_span, s.transform) = (box_width, span, transform);
    });
}

fn resize(spec: &mut TextSpec, area: Area, (gx, gy): Grip, (x, y): (f32, f32)) {
    let (mut x0, mut x1, mut y0, mut y1) = (0.0, area.x1, area.y0, area.y1);
    match gx {
        -1 => x0 = x.min(x1 - LEAST),
        1 => x1 = x.max(LEAST),
        _ => {}
    }
    match gy {
        -1 => y0 = y.min(y1 - LEAST),
        1 => y1 = y.max(y0 + LEAST),
        _ => {}
    }
    // Text space starts at the left edge of the box.
    let moved = Affine::new(spec.transform) * Affine::translate((f64::from(x0), 0.0));
    spec.transform = moved.as_coeffs();
    spec.box_width = Some(x1 - x0);
    spec.box_span = Some([y0, y1]);
}

/// The pointer over a handle, or where a drag would turn the box.
pub(super) fn cursor(app: &PhotogonApp, p: Pos2) -> Option<CursorIcon> {
    Some(match hold(app, p)?.hold {
        Hold::Grip((0, _)) => CursorIcon::ResizeVertical,
        Hold::Grip((_, 0)) => CursorIcon::ResizeHorizontal,
        Hold::Grip((x, y)) if x == y => CursorIcon::ResizeNwSe,
        Hold::Grip(_) => CursorIcon::ResizeNeSw,
        Hold::Turn(_) => CursorIcon::Alias,
    })
}
