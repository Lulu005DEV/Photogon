//! Guides, the grid, what snapping caught and smart guide lines, drawn over
//! the picture.

use egui::{Color32, Painter, Pos2, Stroke, pos2};
use photogon_core::doc::Orientation;
use photogon_core::snap::Grid;

use super::view::View;
use crate::app::PhotogonApp;

const CAUGHT: Color32 = Color32::from_rgb(0xff, 0xe0, 0x66);
const SMART: Color32 = Color32::from_rgb(0xff, 0x4f, 0xd0);

/// A line across the whole view at one position, whatever the view's turn.
fn across(view: View, vertical: bool, at: f32) -> [Pos2; 2] {
    let reach = view.area.size().length() / view.scale().max(1e-6) + 10.0;
    let c = view.center;
    let (a, b) = if vertical {
        (pos2(at, c.y - reach), pos2(at, c.y + reach))
    } else {
        (pos2(c.x - reach, at), pos2(c.x + reach, at))
    };
    [view.to_screen(a), view.to_screen(b)]
}

pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    let Some(tab) = app.tab() else {
        return;
    };
    let s = &app.settings.guides;
    let prefs = &app.settings.view;
    let [r, g, b] = prefs.guide_color;
    let guide = Stroke::new(1.0, Color32::from_rgb(r, g, b));
    let (w, h) = (tab.doc.width as f32, tab.doc.height as f32);
    if s.grid_shown() {
        grid(painter, view, s.grid, prefs.grid_color, (w, h));
    }
    if s.guides_shown() {
        for g in &tab.doc.extras.marks.guides {
            painter.line_segment(
                across(view, g.orientation == Orientation::Vertical, g.at),
                guide,
            );
        }
    }
    // A guide on its way out of a ruler is not in the document yet.
    if let Some(d) = app.workspace.guide_drag.filter(|d| d.index.is_none()) {
        let vertical = d.orientation == Orientation::Vertical;
        painter.line_segment(across(view, vertical, d.at), guide);
    }
    let snap = &app.workspace.snap;
    for &(vertical, at) in &snap.caught {
        painter.line_segment(across(view, vertical, at), Stroke::new(1.0, CAUGHT));
    }
    for l in &snap.smart {
        let (a, b) = if l.vertical {
            (pos2(l.at, l.from), pos2(l.at, l.to))
        } else {
            (pos2(l.from, l.at), pos2(l.to, l.at))
        };
        painter.line_segment(
            [view.to_screen(a), view.to_screen(b)],
            Stroke::new(1.0, SMART),
        );
    }
}

/// Lines every `step`, stronger every `spacing`, over the picture only.
fn grid(painter: &Painter, view: View, grid: Grid, color: [u8; 3], (w, h): (f32, f32)) {
    let [r, g, b] = color;
    let faint = |alpha| Stroke::new(1.0, Color32::from_rgba_unmultiplied(r, g, b, alpha));
    let scale = view.scale();
    let mut step = grid.step();
    // Too close together to be useful: show the main lines only.
    if step * scale < 4.0 {
        step = grid.spacing;
    }
    if step * scale < 4.0 {
        return;
    }
    let (minor, major) = (faint(28), faint(70));
    let lines = |along: f32, vertical: bool| {
        let count = ((along / step) as usize).min(1500);
        for i in 0..=count {
            let at = i as f32 * step;
            let on_major = ((at / grid.spacing).round() * grid.spacing - at).abs() < 1e-3;
            let (a, b) = if vertical {
                (pos2(at, 0.0), pos2(at, h))
            } else {
                (pos2(0.0, at), pos2(w, at))
            };
            let stroke = if on_major { major } else { minor };
            painter.line_segment([view.to_screen(a), view.to_screen(b)], stroke);
        }
    };
    lines(w, true);
    lines(h, false);
}
