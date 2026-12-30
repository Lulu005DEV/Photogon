//! Drawing a curve by hand, and the buttons that switch to it and back.

use egui::{Pos2, Ui};
use photogon_core::adjust::curve_drawn::{drawn, is_drawn, pointed, smoothed, stroke};

use super::adjust_session::Session;
use crate::icons::{self, Icon};

/// Points or pencil, and Smooth for what the pencil drew.
pub fn buttons(ui: &mut Ui, points: &mut Vec<(u8, u8)>, s: &mut Session) {
    let by_hand = is_drawn(points);
    let tip = "Edit points to modify the curve";
    if icons::prim_button(ui, icons::CURVE_POINTS, tip, !by_hand, 24.0).clicked() && by_hand {
        *points = pointed(points);
        (s.point, s.held, s.drew) = (None, None, None);
    }
    let tip = "Draw to modify the curve";
    if icons::button(ui, Icon::Pencil, tip, by_hand, 24.0).clicked() && !by_hand {
        *points = drawn(points);
        (s.point, s.held, s.drew) = (None, None, None);
    }
    let smooth = ui.add_enabled(by_hand, egui::Button::new("Smooth"));
    if smooth
        .on_hover_text("Evens out what the pencil drew")
        .clicked()
    {
        *points = smoothed(points);
    }
}

/// Draws while the button is held over the graph. `at` is the level under the
/// pointer and `began` whether the button went down there just now.
pub fn draw(
    points: &mut Vec<(u8, u8)>,
    s: &mut Session,
    (began, down): (bool, bool),
    at: Option<(u8, u8)>,
) {
    let Some(at) = at.filter(|_| down) else {
        s.drew = None;
        return;
    };
    if began {
        s.drew = Some(at);
    }
    if let Some(from) = s.drew {
        stroke(points, from, at);
        s.drew = Some(at);
    }
}

/// Whether `p` can begin a stroke on this graph.
pub fn on(area: egui::Rect, p: Option<Pos2>) -> bool {
    p.is_some_and(|p| area.contains(p))
}
