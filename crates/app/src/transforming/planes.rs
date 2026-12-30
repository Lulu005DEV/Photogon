//! Perspective Warp: planes are marked on the picture in Layout, then their
//! corners are moved in Warp.

use egui::{Key, Pos2, Vec2, pos2};
use photogon_core::transform::Facets;

use super::drag::{Drag, Grip};
use super::{Session, refresh};
use crate::app::PhotogonApp;
use crate::tools::{Phase, Pointer};

pub(super) type Spot = [f64; 2];

fn spot(p: Pos2) -> Spot {
    [f64::from(p.x), f64::from(p.y)]
}

pub(super) fn pos(p: Spot) -> Pos2 {
    pos2(p[0] as f32, p[1] as f32)
}

/// The nearest corner to `at`.
fn corner(points: &[Spot], at: Pos2, reach: f32) -> Option<usize> {
    let all = points.iter().map(|p| pos(*p).distance(at)).enumerate();
    all.filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

fn side(s: &Session, at: Pos2, reach: f32) -> Option<[usize; 2]> {
    let points = &s.facets.to;
    s.facets.sides().into_iter().find(|[a, b]| {
        let (a, b) = (pos(points[*a]), pos(points[*b]));
        let way = b - a;
        let t = ((at - a).dot(way) / way.length_sq().max(1e-6)).clamp(0.0, 1.0);
        (a + way * t).distance(at) <= reach
    })
}

fn press(s: &mut Session, p: Pointer, reach: f32) -> bool {
    let at = pos2(p.x, p.y);
    let laying = s.laying_out;
    let points = if laying { &s.facets.from } else { &s.facets.to };
    let near = corner(points, at, reach);
    let on = s.facets.face_at(spot(at), !laying);
    let mut changed = false;
    let grip = match (near, on) {
        (Some(i), _) => Some(Grip::Layout(i)),
        _ if !laying && p.shift => {
            if let Some(side) = side(s, at, reach) {
                s.facets.straighten_side(side);
                s.touched = true;
                changed = true;
            }
            None
        }
        (None, Some(f)) => {
            s.plane = Some(f);
            laying.then_some(Grip::Whole)
        }
        // A new plane is drawn on what is still free.
        (None, None) if laying => Some(Grip::Fresh),
        _ => None,
    };
    s.drag = grip.map(|grip| Drag {
        grip,
        from: at,
        start: s.snapshot(),
    });
    changed
}

/// Handles a pointer event; true when the result changed.
pub(super) fn pointer(s: &mut Session, p: Pointer, reach: f32) -> bool {
    let at = pos2(p.x, p.y);
    if p.phase == Phase::Press {
        return press(s, p, reach);
    }
    let Some(drag) = s.drag.clone() else {
        return false;
    };
    let delta = at - drag.from;
    let by = [f64::from(delta.x), f64::from(delta.y)];
    let start = &drag.start.facets;
    let join = f64::from(reach) * 1.5;
    match drag.grip {
        Grip::Layout(i) if s.laying_out => {
            s.facets.clone_from(start);
            s.facets.from[i] = [start.from[i][0] + by[0], start.from[i][1] + by[1]];
            if p.phase == Phase::Release {
                s.facets.join(join);
            }
            s.facets.to.clone_from(&s.facets.from);
            false
        }
        Grip::Layout(i) => {
            s.facets.to[i] = [start.to[i][0] + by[0], start.to[i][1] + by[1]];
            s.touched |= delta != Vec2::ZERO;
            true
        }
        Grip::Whole => {
            let Some(f) = s.plane.filter(|f| *f < start.faces.len()) else {
                return false;
            };
            s.facets.clone_from(start);
            for i in start.faces[f] {
                s.facets.from[i] = [start.from[i][0] + by[0], start.from[i][1] + by[1]];
            }
            if p.phase == Phase::Release {
                s.facets.join(join);
            }
            s.facets.to.clone_from(&s.facets.from);
            false
        }
        Grip::Fresh => {
            s.facets.clone_from(start);
            if delta.x.abs().min(delta.y.abs()) > reach {
                let r = egui::Rect::from_two_pos(drag.from, at);
                let corners = [
                    r.left_top(),
                    r.right_top(),
                    r.right_bottom(),
                    r.left_bottom(),
                ];
                let near = if p.phase == Phase::Release { join } else { 0.0 };
                s.facets.add(corners.map(spot), near);
                s.plane = Some(s.facets.faces.len() - 1);
            }
            false
        }
        _ => false,
    }
}

impl Session {
    /// The plane that was clicked last is taken away.
    pub fn remove_plane(&mut self) -> bool {
        let plane = self.plane.take();
        let some = plane.filter(|f| *f < self.facets.faces.len() && self.facets.faces.len() > 1);
        let Some(f) = some.filter(|_| self.laying_out) else {
            return false;
        };
        self.facets.remove(f);
        true
    }

    /// The planes are marked: from here their corners are moved.
    pub fn finish_layout(&mut self) {
        self.facets.to.clone_from(&self.facets.from);
        self.laying_out = false;
        self.touched = false;
    }

    pub fn mark_plane_again(&mut self) {
        self.facets.to.clone_from(&self.facets.from);
        self.laying_out = true;
        self.touched = false;
    }

    pub(super) fn straighten(&mut self, upright: bool, level: bool) {
        self.facets.straighten(upright, level);
        self.touched = true;
    }
}

/// The planes to begin with: one, over the middle of the box.
pub(super) fn first(corners: [Pos2; 4]) -> Facets {
    Facets::one(corners.map(spot))
}

/// L and W change over, Delete takes the chosen plane away.
pub fn keys(app: &mut PhotogonApp, ctx: &egui::Context) {
    let Some(s) = &mut app.transform else {
        return;
    };
    if s.mode != super::Mode::PerspectiveWarp || ctx.egui_wants_keyboard_input() {
        return;
    }
    let hit = |key| ctx.input(|i| i.key_pressed(key) && i.modifiers.is_none());
    if hit(Key::Delete) || hit(Key::Backspace) {
        s.remove_plane();
    } else if hit(Key::L) && !s.laying_out {
        s.mark_plane_again();
        refresh(app, ctx);
    } else if hit(Key::W) && s.laying_out {
        s.finish_layout();
        refresh(app, ctx);
    }
}
