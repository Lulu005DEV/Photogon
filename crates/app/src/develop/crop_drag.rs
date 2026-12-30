//! Dragging the frame of the Crop tool, and drawing it.

use egui::{Color32, CursorIcon, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::board::WHOLE;
use super::crop::Grab;
use super::session::Session;
use crate::canvas::view::View;
use crate::tools::input::{Phase, Pointer};
use crate::tools::overlay;

const SIDES: [(i8, i8); 8] = [
    (-1, -1),
    (1, -1),
    (1, 1),
    (-1, 1),
    (0, -1),
    (1, 0),
    (0, 1),
    (-1, 0),
];

fn knob(r: Rect, (x, y): (i8, i8)) -> Pos2 {
    r.center() + vec2(f32::from(x) * r.width(), f32::from(y) * r.height()) / 2.0
}

fn grabbed(r: Rect, at: Pos2, reach: f32) -> Grab {
    let near = SIDES.iter().find(|s| knob(r, **s).distance(at) < reach);
    if let Some(&(x, y)) = near {
        return Grab::Side(x, y);
    }
    let out = r.expand(reach);
    if !out.contains(at) {
        return Grab::Turn;
    }
    let side = |v: f32, low: f32, high: f32| {
        if (v - low).abs() < reach {
            -1
        } else {
            i8::from((v - high).abs() < reach)
        }
    };
    let on = (side(at.x, r.min.x, r.max.x), side(at.y, r.min.y, r.max.y));
    if on == (0, 0) {
        Grab::Move
    } else {
        Grab::Side(on.0, on.1)
    }
}

fn dragged(from: Rect, (x, y): (i8, i8), by: Vec2, ratio: Option<f32>) -> Rect {
    let mut r = from;
    let least = 16.0;
    match x {
        -1 => r.min.x = (r.min.x + by.x).min(r.max.x - least),
        1 => r.max.x = (r.max.x + by.x).max(r.min.x + least),
        _ => {}
    }
    match y {
        -1 => r.min.y = (r.min.y + by.y).min(r.max.y - least),
        1 => r.max.y = (r.max.y + by.y).max(r.min.y + least),
        _ => {}
    }
    let Some(ratio) = ratio else {
        return r;
    };
    // The side that was pulled further leads; the corner across stays.
    let wide = if y == 0 || (x != 0 && r.width() / ratio > r.height()) {
        r.width()
    } else {
        r.height() * ratio
    };
    let size = vec2(wide, wide / ratio);
    let still = knob(from, (-x, -y));
    let middle = still + vec2(f32::from(x) * size.x, f32::from(y) * size.y) / 2.0;
    Rect::from_center_size(middle, size)
}

pub(super) fn pointer(s: &mut Session, p: Pointer) {
    let Some(board) = s.board() else {
        return;
    };
    let at = pos2(p.x, p.y);
    let now = s.photo().now.crop.unwrap_or(WHOLE);
    if s.crop.straighten || p.ctrl && p.phase == Phase::Press {
        s.crop.straighten = true;
        return straighten(s, at, p.phase, now.angle);
    }
    match p.phase {
        Phase::Press => {
            let r = board.rect(now);
            let reach = 9.0 / s.view.scale();
            s.crop.grab = Some((grabbed(r, at, reach), r, at, now.angle));
        }
        Phase::Drag | Phase::Release => {
            let Some((grab, from, began, angle)) = s.crop.grab else {
                return;
            };
            if p.phase == Phase::Release {
                s.crop.grab = None;
            }
            match grab {
                Grab::Turn => {
                    let c = from.center();
                    let by = (at - c).angle() - (began - c).angle();
                    let by = (by.to_degrees() + 540.0).rem_euclid(360.0) - 180.0;
                    s.turn_to(angle - by);
                }
                Grab::Move | Grab::Side(..) => {
                    let new = match grab {
                        Grab::Side(x, y) => dragged(from, (x, y), at - began, s.ratio()),
                        _ => from.translate(at - began),
                    };
                    let made = board.crop(board.limit(from, new));
                    s.crop.wish = Some(made);
                    s.set_crop(made);
                }
            }
        }
    }
}

fn straighten(s: &mut Session, at: Pos2, phase: Phase, angle: f32) {
    let here = [at.x, at.y];
    match phase {
        Phase::Press => s.line = Some([here, here]),
        Phase::Drag => {
            if let Some(l) = &mut s.line {
                l[1] = here;
            }
        }
        Phase::Release => {
            s.crop.straighten = false;
            if let Some([a, b]) = s.line.take() {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                if dx.hypot(dy) * s.view.scale() > 8.0 {
                    let lies = dy.atan2(dx).to_degrees();
                    s.turn_to(angle + lies - (lies / 90.0).round() * 90.0);
                }
            }
        }
    }
}

pub(super) fn draw(s: &Session, ui: &Ui, painter: &Painter, view: View, at: Option<Pos2>) {
    let Some(board) = s.board() else {
        return;
    };
    let r = board.rect(s.photo().now.crop.unwrap_or(WHOLE));
    let on = Rect::from_two_pos(view.to_screen(r.min), view.to_screen(r.max));
    let all = painter.clip_rect();
    let shade = Color32::from_black_alpha(150);
    for part in [
        Rect::from_min_max(all.min, pos2(all.max.x, on.min.y)),
        Rect::from_min_max(pos2(all.min.x, on.max.y), all.max),
        Rect::from_min_max(pos2(all.min.x, on.min.y), pos2(on.min.x, on.max.y)),
        Rect::from_min_max(pos2(on.max.x, on.min.y), pos2(all.max.x, on.max.y)),
    ] {
        painter.rect_filled(part, 0.0, shade);
    }
    let thin = Stroke::new(1.0, Color32::from_white_alpha(90));
    let parts = if s.crop.grab.is_some_and(|g| g.0 == Grab::Turn) {
        9
    } else {
        3
    };
    for i in 1..parts {
        let t = i as f32 / parts as f32;
        painter.vline(on.min.x + t * on.width(), on.y_range(), thin);
        painter.hline(on.x_range(), on.min.y + t * on.height(), thin);
    }
    painter.rect_stroke(
        on,
        0.0,
        Stroke::new(1.0, Color32::WHITE),
        StrokeKind::Middle,
    );
    for side in SIDES {
        overlay::handle(painter, knob(on, side));
    }
    if let Some([a, b]) = s.line {
        overlay::line(painter, view.to_screen(a.into()), view.to_screen(b.into()));
    }
    if let Some(at) = at {
        let grab = s.crop.grab.map_or_else(|| grabbed(on, at, 9.0), |g| g.0);
        ui.ctx().set_cursor_icon(match grab {
            _ if s.crop.straighten => CursorIcon::Crosshair,
            Grab::Move => CursorIcon::Move,
            Grab::Turn => CursorIcon::Alias,
            Grab::Side(0, _) => CursorIcon::ResizeVertical,
            Grab::Side(_, 0) => CursorIcon::ResizeHorizontal,
            Grab::Side(x, y) if x == y => CursorIcon::ResizeNwSe,
            Grab::Side(..) => CursorIcon::ResizeNeSw,
        });
    }
}
