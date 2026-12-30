//! Path Selection on a shape layer: whole parts of the shape are moved or
//! copied and stay what they are, a rounded rectangle for one.

use kurbo::{Affine, Vec2};
use photogon_core::doc::{CombineOp, PenPath, ShapeKind, ShapeSpec};
use photogon_core::vector::combine::{as_part, join};
use photogon_core::vector::live;
use photogon_core::{LayerId, LayerKind};

use super::path_hit::sub_at;
use super::path_place::Place;
use super::{Phase, Pointer, fill, shape_handles};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// Screen distance within which a click grabs a part by its outline.
const REACH: f32 = 8.0;

#[derive(Clone, Debug)]
pub struct Carried {
    layer: LayerId,
    start: ShapeSpec,
    /// Which part of a combined shape.
    part: Option<usize>,
    from: (f32, f32),
}

/// The part of the shape that subpath `sub` of its outline belongs to.
pub fn part_of(path: &PenPath, sub: usize) -> usize {
    let starts = (1..=sub).filter(|&i| path.subpaths[i].op.is_some());
    starts.count()
}

/// The subpaths of a part, by index.
fn subs_of(path: &PenPath, part: usize) -> Vec<usize> {
    (0..path.subpaths.len())
        .filter(|&i| part_of(path, i) == part)
        .collect()
}

/// The part that is picked in the active shape, if just one is.
pub fn picked_part(app: &PhotogonApp) -> Option<(LayerId, usize)> {
    let tab = app.tab()?;
    let pen = &app.tools.pen;
    let Place::Shape(id) = pen.place(tab) else {
        return None;
    };
    let path = pen.current(tab)?;
    let first = *pen.pick.subs.first()?;
    let part = part_of(&path, first.min(path.subpaths.len().checked_sub(1)?));
    let same = pen.pick.subs.iter().all(|&s| part_of(&path, s) == part);
    same.then_some((id, part))
}

fn shifted(spec: &ShapeSpec, part: Option<usize>, by: Vec2) -> ShapeSpec {
    let mut out = spec.clone();
    match (&mut out.kind, part) {
        (ShapeKind::Combined { parts }, Some(i)) => {
            let whole = Affine::new(spec.transform);
            if let Some(p) = parts.get_mut(i) {
                let m = whole.inverse() * Affine::translate(by) * whole * Affine::new(p.transform);
                p.transform = m.as_coeffs();
            }
        }
        _ => live::shift(&mut out, by),
    }
    out
}

fn press(app: &mut PhotogonApp, view: View, p: Pointer) -> bool {
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return false;
    };
    let pen = &mut app.tools.pen;
    let Place::Shape(id) = pen.place(tab) else {
        return false;
    };
    let (Some(path), Some(layer)) = (pen.current(tab), tab.doc.layer(id)) else {
        return false;
    };
    let LayerKind::Shape(spec) = &layer.props.kind else {
        return false;
    };
    pen.pick.spots.clear();
    let Some(sub) = sub_at(&path, [p.x, p.y], REACH / view.scale()) else {
        pen.pick.subs.clear();
        return true;
    };
    let mut start = spec.as_ref().clone();
    let combined = matches!(start.kind, ShapeKind::Combined { .. });
    let mut part = combined.then(|| part_of(&path, sub));
    if p.alt {
        // A copy of the part is added to the shape and moved away.
        let copy = match (&start.kind, part) {
            (ShapeKind::Combined { parts }, Some(i)) => parts.get(i).cloned(),
            _ => Some(as_part(&start, (0, 0), CombineOp::Add)),
        };
        if let Some(copy) = copy {
            start = join(&start, (0, 0), copy);
        }
        if let ShapeKind::Combined { parts } = &start.kind {
            part = parts.len().checked_sub(1);
        }
    }
    pen.pick.subs = match part {
        Some(i) if !p.alt => subs_of(&path, i),
        _ => (0..path.subpaths.len()).collect(),
    };
    app.tools.shape_carried = Some(Carried {
        layer: id,
        start,
        part,
        from: (p.x, p.y),
    });
    true
}

/// Takes the pointer while a shape layer's own outline is chosen.
pub fn pointer(app: &mut PhotogonApp, view: View, p: Pointer) -> bool {
    if shape_handles::pointer(app, view, p) {
        return true;
    }
    if p.phase == Phase::Press {
        return press(app, view, p);
    }
    let Some(c) = app.tools.shape_carried.clone() else {
        return false;
    };
    let at = fill::constrain(c.from, (p.x, p.y), p.shift);
    let by = Vec2::new(f64::from(at.0 - c.from.0), f64::from(at.1 - c.from.1));
    if by.hypot() * f64::from(view.scale()) > 2.0 {
        crate::panels::vector::update_shape(app, c.layer, shifted(&c.start, c.part, by));
    }
    if p.phase == Phase::Release {
        app.tools.shape_carried = None;
        if let Some(tab) = app.tab_mut() {
            tab.finish_gesture();
        }
    }
    true
}

/// Moves the picked part, or the whole shape, by the arrow keys.
pub fn nudge(app: &mut PhotogonApp, by: (f32, f32)) -> bool {
    let picked = picked_part(app);
    let Some(tab) = app.tab() else {
        return false;
    };
    let Place::Shape(id) = app.tools.pen.place(tab) else {
        return false;
    };
    let Some(LayerKind::Shape(spec)) = tab.doc.layer(id).map(|l| &l.props.kind) else {
        return false;
    };
    let by = Vec2::new(f64::from(by.0), f64::from(by.1));
    let next = shifted(spec, picked.map(|p| p.1), by);
    crate::panels::vector::update_shape(app, id, next);
    if let Some(tab) = app.tab_mut() {
        tab.finish_gesture();
    }
    true
}

/// Changes how the picked part meets the parts below it. False when no part
/// of a combined shape is picked.
pub fn set_op(app: &mut PhotogonApp, op: CombineOp) -> bool {
    let Some((id, part)) = picked_part(app) else {
        return false;
    };
    let Some(LayerKind::Shape(spec)) = app
        .tab()
        .and_then(|t| t.doc.layer(id))
        .map(|l| &l.props.kind)
    else {
        return false;
    };
    let mut next = spec.as_ref().clone();
    let ShapeKind::Combined { parts } = &mut next.kind else {
        return false;
    };
    let Some(p) = parts.get_mut(part) else {
        return false;
    };
    p.op = op;
    crate::panels::vector::update_shape(app, id, next);
    if let Some(tab) = app.tab_mut() {
        tab.finish_gesture();
    }
    true
}
