//! The pixel grid and the edges of the picked layers (View > Show).

use egui::{Color32, Painter, Pos2, Rect, Stroke, pos2};
use photogon_core::transform::transform_bounds_whole;

use super::view::View;
use crate::app::PhotogonApp;

/// The zoom above which single pixels are outlined.
const PIXELS_FROM: f32 = 5.0;
const EDGE: Color32 = Color32::from_rgb(0x4d, 0x9d, 0xff);

pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    let Some(tab) = app.tab() else {
        return;
    };
    let s = &app.settings.guides;
    if s.shows(|s| s.pixel_grid) && view.zoom > PIXELS_FROM {
        pixels(painter, view, (tab.doc.width, tab.doc.height));
    }
    if s.shows(|s| s.layer_edges) && app.transform.is_none() {
        for id in tab.targets() {
            if let Some(a) = transform_bounds_whole(&tab.doc, id) {
                let (x, y) = (a.x as f32, a.y as f32);
                let (r, b) = (a.right() as f32, a.bottom() as f32);
                let corners = [pos2(x, y), pos2(r, y), pos2(r, b), pos2(x, b)];
                let corners = corners.map(|p| view.to_screen(p));
                super::turned::border(painter, corners, Stroke::new(1.0, EDGE));
            }
        }
    }
}

/// Thin lines between the pixels that are on screen.
fn pixels(painter: &Painter, view: View, (w, h): (u32, u32)) {
    let clip = painter.clip_rect();
    let seen = [
        clip.left_top(),
        clip.right_top(),
        clip.right_bottom(),
        clip.left_bottom(),
    ];
    let seen = Rect::from_points(&seen.map(|p| view.to_doc(p)));
    let area = seen.intersect(Rect::from_min_max(Pos2::ZERO, pos2(w as f32, h as f32)));
    if !area.is_positive() {
        return;
    }
    let line = Stroke::new(1.0, Color32::from_rgba_unmultiplied(128, 128, 128, 90));
    let draw = |a: Pos2, b: Pos2| {
        painter.line_segment([view.to_screen(a), view.to_screen(b)], line);
    };
    for x in area.left().ceil() as i32..=area.right().floor() as i32 {
        draw(pos2(x as f32, area.top()), pos2(x as f32, area.bottom()));
    }
    for y in area.top().ceil() as i32..=area.bottom().floor() as i32 {
        draw(pos2(area.left(), y as f32), pos2(area.right(), y as f32));
    }
}
