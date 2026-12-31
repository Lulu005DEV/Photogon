//! Dragging the box: move inside, scale by handles, rotate outside, move
//! the reference point. The bending modes are in `bend.rs`.

use egui::{Context, Pos2, Vec2, pos2, vec2};
use photogon_core::transform::{Facets, Lattice, Pin};

use super::{Mode, Only, Params, Session, bend, refresh};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::tools::{Phase, Pointer};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    Move,
    Rotate,
    /// A handle at -1, 0 or 1 on each axis.
    Scale(f32, f32),
    /// The reference point.
    Pivot,
    /// A corner (0 to 3, clockwise from top left).
    Corner(usize),
    /// The middle of an edge: top, right, bottom, left.
    Edge(usize),
    /// A control point of the Warp grid.
    Point(usize),
    /// A place on the warped surface, each 0 to 1.
    Surface(f32, f32),
    Pin(usize),
    /// A corner of the planes of Perspective Warp, and a new plane.
    Layout(usize),
    Fresh,
    /// Everything moves.
    Whole,
}

/// What was where when the drag began.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub params: Params,
    pub quad: [Pos2; 4],
    pub grid: Lattice,
    pub pins: Vec<Pin>,
    pub facets: Facets,
}

#[derive(Clone, Debug)]
pub struct Drag {
    pub grip: Grip,
    pub from: Pos2,
    pub start: Snapshot,
}

impl Session {
    pub(super) fn snapshot(&self) -> Snapshot {
        Snapshot {
            params: self.params,
            quad: self.quad,
            grid: self.grid.clone(),
            pins: self.pins.clone(),
            facets: self.facets.clone(),
        }
    }
}

/// The eight handles round a box, from -1 to 1 on each axis from the middle.
pub const HANDLES: [(f32, f32); 8] = [
    (-1.0, -1.0),
    (0.0, -1.0),
    (1.0, -1.0),
    (1.0, 0.0),
    (1.0, 1.0),
    (0.0, 1.0),
    (-1.0, 1.0),
    (-1.0, 0.0),
];

pub(super) fn grip_at(session: &Session, at: Pos2, reach: f32, pivot: bool) -> Grip {
    let only = session.only;
    if only == Only::Rotate {
        return Grip::Rotate;
    }
    for (hx, hy) in HANDLES {
        if session.point(hx, hy).distance(at) <= reach {
            return Grip::Scale(hx, hy);
        }
    }
    if pivot && session.pivot_point().distance(at) <= reach {
        return Grip::Pivot;
    }
    let p = session.params;
    let local = p.unlean(at - p.center);
    let half = session.size() / 2.0 * p.scale;
    if local.x.abs() <= half.x.abs() && local.y.abs() <= half.y.abs() || only == Only::Scale {
        Grip::Move
    } else {
        Grip::Rotate
    }
}

fn keep(v: f32) -> f32 {
    if v.abs() < 0.01 { 0.01 } else { v }
}

/// New parameters for a handle dragged to `to`.
fn scaled(
    session: &Session,
    start: Params,
    h: Vec2,
    to: Pos2,
    free: bool,
    centred: bool,
) -> Params {
    let half = session.size() / 2.0;
    // The point that stays put: the reference point, or the opposite handle.
    let pin = if centred { session.pivot } else { -h };
    let anchor = session.point_of(start, pin);
    let span = half * (h - pin);
    let reach = start.unlean(to - anchor);
    let mut scale = start.scale;
    if h.x != 0.0 && h.y != 0.0 && !free {
        // Corners keep the proportions: project onto the old diagonal.
        let diagonal = span * start.scale;
        let factor = reach.dot(diagonal) / diagonal.length_sq().max(1e-6);
        scale = start.scale * factor;
    } else {
        if h.x != 0.0 && span.x.abs() > 1e-6 {
            scale.x = reach.x / span.x;
        }
        if h.y != 0.0 && span.y.abs() > 1e-6 {
            scale.y = reach.y / span.y;
        }
    }
    scale = vec2(keep(scale.x), keep(scale.y));
    Params {
        center: anchor - start.lean(half * pin * scale),
        scale,
        ..start
    }
}

/// `link` keeps the proportions unless Shift is held; `pivot` lets the
/// reference point be dragged.
fn free(session: &mut Session, p: Pointer, reach: f32, (link, pivot): (bool, bool)) -> bool {
    let at = pos2(p.x, p.y);
    if p.phase == Phase::Press {
        let grip = grip_at(session, at, reach, pivot);
        session.drag = Some(Drag {
            grip,
            from: at,
            start: session.snapshot(),
        });
        return false;
    }
    let Some(drag) = session.drag.clone() else {
        return false;
    };
    let start = drag.start.params;
    let next = match drag.grip {
        Grip::Move => Params {
            center: start.center + (at - drag.from).round(),
            ..start
        },
        Grip::Rotate => {
            let pivot = session.pivot_point_of(start);
            let a = (drag.from - pivot).angle();
            let mut angle = start.angle + (at - pivot).angle() - a;
            if p.shift {
                let step = std::f32::consts::PI / 12.0;
                angle = (angle / step).round() * step;
            }
            session.pinned(Params { angle, ..start }, pivot)
        }
        Grip::Scale(hx, hy) => scaled(session, start, vec2(hx, hy), at, p.shift == link, p.alt),
        Grip::Pivot => {
            let local = start.unlean(at - start.center);
            let half = session.size() / 2.0 * start.scale;
            // It may be put outside the box.
            session.pivot = vec2(local.x / keep(half.x), local.y / keep(half.y));
            return false;
        }
        _ => return false,
    };
    let changed = next != session.params;
    session.params = next;
    changed
}

pub fn pointer(app: &mut PhotogonApp, ctx: &Context, view: View, p: Pointer) {
    let reach = 9.0 / view.scale();
    let o = app.tools.options.transform;
    let Some(session) = &mut app.transform else {
        return;
    };
    let changed = match session.mode {
        Mode::Free => free(session, p, reach, (o.link, o.pivot)),
        Mode::PerspectiveWarp => super::planes::pointer(session, p, reach),
        _ => bend::pointer(session, p, reach),
    };
    if p.phase == Phase::Release {
        session.drag = None;
    }
    if changed {
        refresh(app, ctx);
    }
    if p.phase == Phase::Release {
        super::finish::let_go(app);
    }
}
