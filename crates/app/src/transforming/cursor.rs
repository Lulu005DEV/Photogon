//! The pointer over a transform box: arrows along the way a handle goes, and
//! a bent arrow where the box turns.

use egui::{Color32, CursorIcon, Key, Painter, Pos2, Shape, Stroke, Ui, Vec2, pos2};

use super::drag::{Grip, grip_at};
use super::{Mode, controls};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// The system's two-headed arrow closest to the direction `along`.
fn arrows(along: Vec2) -> CursorIcon {
    let eighth = std::f32::consts::FRAC_PI_4;
    match (along.angle() / eighth).round() as i32 {
        0 | 4 | -4 => CursorIcon::ResizeHorizontal,
        1 | -3 => CursorIcon::ResizeNwSe,
        2 | -2 => CursorIcon::ResizeVertical,
        _ => CursorIcon::ResizeNeSw,
    }
}

/// Part of a circle about the box, with a head at each end; white with a
/// dark edge, so that it shows on every picture.
fn turning(painter: &Painter, at: Pos2, middle: Pos2) {
    const RADIUS: f32 = 12.0;
    const HALF: f32 = 0.8;
    let out = (at - middle).angle();
    let center = at - Vec2::angled(out) * RADIUS;
    let on = |a: f32| center + Vec2::angled(out + a) * RADIUS;
    let arc: Vec<Pos2> = (0..=16)
        .map(|i| on(HALF * (i as f32 / 8.0 - 1.0)))
        .collect();
    let head = |end: f32| {
        let foot = on(end * HALF);
        let across = Vec2::angled(out + end * HALF);
        let ahead = across.rot90() * -end;
        vec![foot + across * 5.0, foot + ahead * 7.0, foot - across * 5.0]
    };
    let dark = Color32::from_black_alpha(220);
    for (color, width, edge) in [(dark, 5.0, 3.0), (Color32::WHITE, 2.2, 0.0)] {
        painter.add(Shape::line(arc.clone(), Stroke::new(width, color)));
        for end in [-1.0, 1.0] {
            let edge = Stroke::new(edge, color);
            painter.add(Shape::convex_polygon(head(end), color, edge));
        }
    }
}

/// Shows what pressing here would do to the box. True when it did, and the
/// tool's own cursor stays away.
pub fn draw(app: &PhotogonApp, ui: &Ui, painter: &Painter, view: View, hovered: bool) -> bool {
    let Some(pointer) = ui.input(|i| i.pointer.latest_pos()) else {
        return false;
    };
    // The space bar moves the picture, and says so.
    if ui.input(|i| i.key_down(Key::Space)) && !app.tools.pressed {
        return false;
    }
    let at = view.to_doc(pointer);
    // Where a place on the box, from -1 to 1 each way, is on the screen.
    let spot: Box<dyn Fn(f32, f32) -> Pos2>;
    let grip = match &app.transform {
        Some(s) if s.mode == Mode::Free => {
            let held = s.drag.as_ref().map(|d| d.grip);
            if held.is_none() && !hovered {
                return false;
            }
            let pivot = app.tools.options.transform.pivot;
            spot = Box::new(move |x, y| view.to_screen(s.point(x, y)));
            held.unwrap_or_else(|| grip_at(s, at, 9.0 / view.scale(), pivot))
        }
        Some(_) => return false,
        None if !hovered => return false,
        None => {
            let Some((grip, r)) = controls::under(app, view, at) else {
                return false;
            };
            let half = r.size() / 2.0;
            spot = Box::new(move |x, y| {
                let c = r.center();
                view.to_screen(pos2(c.x + half.x * x, c.y + half.y * y))
            });
            grip
        }
    };
    let middle = spot(0.0, 0.0);
    let icon = match grip {
        Grip::Scale(x, y) => {
            // Each side counts the same, so that a corner of a wide box
            // still points askew.
            let side = |v: Pos2| (v - middle).normalized();
            let along = match (x != 0.0, y != 0.0) {
                (true, true) => side(spot(x, 0.0)) + side(spot(0.0, y)),
                _ => side(spot(x, y)),
            };
            arrows(along)
        }
        Grip::Rotate => {
            turning(painter, pointer, middle);
            CursorIcon::None
        }
        Grip::Move => CursorIcon::Move,
        _ => CursorIcon::Crosshair,
    };
    ui.ctx().set_cursor_icon(icon);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    #[test]
    fn arrows_follow_the_box() {
        assert_eq!(arrows(vec2(1.0, 0.0)), CursorIcon::ResizeHorizontal);
        assert_eq!(arrows(vec2(-1.0, 0.0)), CursorIcon::ResizeHorizontal);
        assert_eq!(arrows(vec2(0.0, -1.0)), CursorIcon::ResizeVertical);
        assert_eq!(arrows(vec2(1.0, 1.0)), CursorIcon::ResizeNwSe);
        assert_eq!(arrows(vec2(-1.0, -1.0)), CursorIcon::ResizeNwSe);
        assert_eq!(arrows(vec2(1.0, -1.0)), CursorIcon::ResizeNeSw);
        assert_eq!(arrows(vec2(-1.0, 1.0)), CursorIcon::ResizeNeSw);
    }
}
