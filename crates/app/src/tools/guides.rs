//! The mirror lines of a brush with symmetry on.

use egui::{Painter, pos2, vec2};
use photogon_core::paint::Symmetry;

use super::{Tool, overlay};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    let brush = match app.tools.current {
        Tool::Brush => app.tools.options.brush,
        Tool::Pencil => app.tools.options.pencil,
        Tool::Eraser => app.tools.options.eraser,
        _ => return,
    };
    let Some(tab) = app.tabs.get(app.current) else {
        return;
    };
    let (w, h) = (tab.doc.width as f32, tab.doc.height as f32);
    let (cx, cy) = brush.symmetry_centre.unwrap_or((w / 2.0, h / 2.0));
    let at = |x: f32, y: f32| view.to_screen(pos2(x, y));
    let vertical = || overlay::line(painter, at(cx, 0.0), at(cx, h));
    let horizontal = || overlay::line(painter, at(0.0, cy), at(w, cy));
    match brush.symmetry {
        Symmetry::Off => {}
        Symmetry::Vertical => vertical(),
        Symmetry::Horizontal => horizontal(),
        Symmetry::Both => {
            vertical();
            horizontal();
        }
        Symmetry::Radial(n) => {
            let reach = w.hypot(h);
            // One ray for each copy, starting where the first copy points.
            for k in 0..n.clamp(2, 32) {
                let a = std::f32::consts::TAU * f32::from(k) / f32::from(n.clamp(2, 32));
                let d = vec2(a.cos(), a.sin()) * reach;
                overlay::line(painter, at(cx, cy), at(cx + d.x, cy + d.y));
            }
        }
    }
}
