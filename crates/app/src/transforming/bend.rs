//! Dragging in the modes that bend the box: Skew, Distort, Perspective,
//! Warp and Puppet Warp.

use egui::{Pos2, Vec2, pos2, vec2};
use photogon_core::transform::Pin;

use super::drag::{Drag, Grip};
use super::{Mode, Session};
use crate::tools::{Phase, Pointer};

fn add(p: Pos2, by: Vec2) -> Pos2 {
    p + by
}

/// The four corners after a handle of the box moved by `delta`.
///
/// Corners are numbered clockwise from the top left, and edge `i` runs
/// from corner `i` to corner `i + 1`.
/// - Distort: a corner goes where it is dragged, an edge takes both its
///   corners with it.
/// - Skew: an edge slides along itself; a corner scales the box away from
///   the opposite corner, keeping the sides parallel.
/// - Perspective: a corner moves and its neighbours along the edges give
///   way the other way, so the sides lean together or apart.
pub fn dragged_quad(mode: Mode, start: [Pos2; 4], grip: Grip, delta: Vec2) -> [Pos2; 4] {
    let mut q = start;
    match (mode, grip) {
        (_, Grip::Whole) => q = start.map(|p| add(p, delta)),
        (Mode::Skew, Grip::Edge(i)) => {
            let along = (start[(i + 1) % 4] - start[i]).normalized();
            let slide = along * delta.dot(along);
            q[i] = add(start[i], slide);
            q[(i + 1) % 4] = add(start[(i + 1) % 4], slide);
        }
        (Mode::Skew, Grip::Corner(i)) => {
            let opposite = start[(i + 2) % 4];
            let (a, b) = (start[(i + 1) % 4] - opposite, start[(i + 3) % 4] - opposite);
            let det = a.x * b.y - a.y * b.x;
            if det.abs() > 1e-3 {
                // delta = alpha * a + beta * b
                let alpha = (delta.x * b.y - delta.y * b.x) / det;
                let beta = (a.x * delta.y - a.y * delta.x) / det;
                q[(i + 1) % 4] = add(opposite, a * (1.0 + alpha));
                q[(i + 3) % 4] = add(opposite, b * (1.0 + beta));
                q[i] = add(start[i], delta);
            }
        }
        (Mode::Perspective, Grip::Corner(i)) => {
            q[i] = add(start[i], delta);
            q[i ^ 1] = add(start[i ^ 1], vec2(-delta.x, 0.0));
            q[3 - i] = add(start[3 - i], vec2(0.0, -delta.y));
        }
        (_, Grip::Corner(i)) => q[i] = add(start[i], delta),
        (_, Grip::Edge(i)) => {
            q[i] = add(start[i], delta);
            q[(i + 1) % 4] = add(start[(i + 1) % 4], delta);
        }
        _ => {}
    }
    q
}

/// Whether `at` is inside the four corners.
fn inside(q: &[Pos2; 4], at: Pos2) -> bool {
    let sides = (0..4).map(|i| {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        (b.x - a.x) * (at.y - a.y) - (b.y - a.y) * (at.x - a.x)
    });
    let sides: Vec<f32> = sides.collect();
    sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
}

fn nearest(points: impl Iterator<Item = (Grip, Pos2)>, at: Pos2, reach: f32) -> Option<Grip> {
    points
        .map(|(grip, p)| (grip, p.distance(at)))
        .filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(grip, _)| grip)
}

/// The handles of the quad being edited, corners before edge middles.
fn quad_grips(q: &[Pos2; 4], edges: bool) -> Vec<(Grip, Pos2)> {
    let mut out: Vec<(Grip, Pos2)> = (0..4).map(|i| (Grip::Corner(i), q[i])).collect();
    if edges {
        out.extend((0..4).map(|i| (Grip::Edge(i), q[i].lerp(q[(i + 1) % 4], 0.5))));
    }
    out
}

fn press(session: &mut Session, at: Pos2, alt: bool, reach: f32) {
    let grip = match session.mode {
        Mode::Warp => super::warp::press(session, at, reach),
        Mode::Puppet => pin_press(session, at, alt, reach),
        _ => nearest(quad_grips(&session.quad, true).into_iter(), at, reach).or(inside(
            &session.quad,
            at,
        )
        .then_some(Grip::Whole)),
    };
    let Some(grip) = grip else {
        session.drag = None;
        return;
    };
    session.drag = Some(Drag {
        grip,
        from: at,
        start: session.snapshot(),
    });
}

/// A click on a pin picks it (with Alt, removes it); a click elsewhere on
/// the picture puts a new pin there.
fn pin_press(session: &mut Session, at: Pos2, alt: bool, reach: f32) -> Option<Grip> {
    let handles = session
        .pins
        .iter()
        .enumerate()
        .map(|(k, pin)| (Grip::Pin(k), pos2(pin.to[0] as f32, pin.to[1] as f32)));
    if let Some(Grip::Pin(k)) = nearest(handles, at, reach) {
        if alt {
            session.pins.remove(k);
            session.pin = None;
            return None;
        }
        session.pin = Some(k);
        return Some(Grip::Pin(k));
    }
    let b = session.bounds;
    let on_picture = at.x >= b.x as f32
        && at.y >= b.y as f32
        && at.x <= b.right() as f32
        && at.y <= b.bottom() as f32;
    if !on_picture {
        return None;
    }
    let spot = [f64::from(at.x), f64::from(at.y)];
    session.pins.push(Pin {
        from: spot,
        to: spot,
    });
    session.pin = Some(session.pins.len() - 1);
    Some(Grip::Pin(session.pins.len() - 1))
}

impl Session {
    /// Takes the pin that is picked away.
    pub fn remove_pin(&mut self) -> bool {
        let Some(k) = self.pin.take() else {
            return false;
        };
        if k < self.pins.len() {
            self.pins.remove(k);
        }
        true
    }
}

/// Handles a pointer event; true when the result changed.
pub fn pointer(session: &mut Session, p: Pointer, reach: f32) -> bool {
    let at = pos2(p.x, p.y);
    if p.phase == Phase::Press {
        press(session, at, p.alt, reach);
        // Adding or removing a pin changes the picture on its own.
        return session.mode == Mode::Puppet && p.alt;
    }
    let Some(drag) = session.drag.clone() else {
        return false;
    };
    let delta = (at - drag.from).round();
    let start = &drag.start;
    match drag.grip {
        Grip::Point(k) => {
            session.grid.clone_from(&start.grid);
            session
                .grid
                .drag(k, [f64::from(delta.x), f64::from(delta.y)]);
            session.shape = None;
        }
        Grip::Surface(u, v) => {
            session.grid.clone_from(&start.grid);
            let spot = (f64::from(u), f64::from(v));
            session
                .grid
                .pull(spot, [f64::from(delta.x), f64::from(delta.y)]);
            session.shape = None;
        }
        Grip::Pin(k) if k < start.pins.len() => {
            session.pins.clone_from(&start.pins);
            session.pins[k].to[0] += f64::from(delta.x);
            session.pins[k].to[1] += f64::from(delta.y);
        }
        grip @ (Grip::Corner(_) | Grip::Edge(_) | Grip::Whole) => {
            session.quad = dragged_quad(session.mode, start.quad, grip, delta);
        }
        _ => return false,
    }
    session.touched = session.touched || delta != Vec2::ZERO;
    true
}
