//! Drawing the transform box, the grids of the bending modes and the pins.

use egui::{Color32, Painter, Pos2, Stroke, pos2};
use photogon_core::transform::puppet_point;

use super::{Mode, Session, drag::HANDLES};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::theme;
use crate::tools::overlay::{handle, line};

fn ring(painter: &Painter, at: Pos2, picked: bool) {
    let fill = if picked {
        theme::mark()
    } else {
        Color32::WHITE
    };
    painter.circle_filled(at, 5.0, fill);
    painter.circle_stroke(at, 5.0, Stroke::new(1.0, Color32::BLACK));
}

pub(super) fn outline(painter: &Painter, corners: [Pos2; 4]) {
    for i in 0..4 {
        line(painter, corners[i], corners[(i + 1) % 4]);
    }
}

pub(super) fn faint(painter: &Painter, a: Pos2, b: Pos2) {
    painter.line_segment([a, b], Stroke::new(1.0, Color32::from_white_alpha(110)));
}

fn quad_handles(painter: &Painter, corners: [Pos2; 4], edges: bool) {
    for i in 0..4 {
        handle(painter, corners[i]);
        if edges {
            handle(painter, corners[i].lerp(corners[(i + 1) % 4], 0.5));
        }
    }
}

fn free(s: &Session, painter: &Painter, view: View, pivot: bool) {
    let at = |hx: f32, hy: f32| view.to_screen(s.point(hx, hy));
    outline(
        painter,
        [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)],
    );
    for (hx, hy) in HANDLES {
        handle(painter, at(hx, hy));
    }
    if pivot {
        ring(painter, view.to_screen(s.pivot_point()), false);
    }
}

fn puppet(s: &Session, painter: &Painter, view: View) {
    let b = s.bounds;
    let steps = 8;
    let moved = |u: f32, v: f32| {
        let p = [
            f64::from(b.x) + f64::from(b.w) * f64::from(u),
            f64::from(b.y) + f64::from(b.h) * f64::from(v),
        ];
        let q = if s.pins.is_empty() {
            p
        } else {
            puppet_point(&s.pins, p)
        };
        view.to_screen(pos2(q[0] as f32, q[1] as f32))
    };
    let at = |k: i32| k as f32 / steps as f32;
    for a in 0..=steps {
        for z in 0..steps {
            faint(painter, moved(at(z), at(a)), moved(at(z + 1), at(a)));
            faint(painter, moved(at(a), at(z)), moved(at(a), at(z + 1)));
        }
    }
    outline(
        painter,
        [
            moved(0.0, 0.0),
            moved(1.0, 0.0),
            moved(1.0, 1.0),
            moved(0.0, 1.0),
        ],
    );
    for (k, pin) in s.pins.iter().enumerate() {
        let spot = view.to_screen(pos2(pin.to[0] as f32, pin.to[1] as f32));
        ring(painter, spot, s.pin == Some(k));
    }
}

pub fn overlay(app: &PhotogonApp, painter: &Painter, view: View) {
    let Some(s) = &app.transform else {
        return;
    };
    match s.mode {
        Mode::Free => free(s, painter, view, app.tools.options.transform.pivot),
        Mode::Skew | Mode::Distort | Mode::Perspective => {
            let corners = s.quad.map(|p| view.to_screen(p));
            outline(painter, corners);
            quad_handles(painter, corners, true);
        }
        Mode::Warp => super::warp::draw(s, painter, view),
        Mode::Puppet => puppet(s, painter, view),
        Mode::PerspectiveWarp => super::planes_bar::draw(s, painter, view),
    }
}
