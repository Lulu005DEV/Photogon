//! The picture in the middle of Select and Mask, with the veil over it.

use egui::{Color32, CursorIcon, Painter, Pos2, Sense, Stroke as Pen, TextureOptions, Ui, pos2};
use photogon_core::{IRect, Plane};

use super::veil::{Cloth, weave};
use super::{Brushing, Look, Session, strokes};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::canvas::{navigate, picture, turned};
use crate::theme;
use crate::tools::{Tool, input, overlay};

/// Makes the veil again when the mask or the look changed.
fn veil(app: &mut PhotogonApp, ui: &Ui) {
    let checker = app.settings.view.checker_colors;
    let red = app.settings.view.quick_mask.color;
    let Some(s) = app.refining.as_mut().filter(|s| s.redraw) else {
        return;
    };
    let original = s.show_original.then(|| s.original_small());
    let (Some(fitted), (w, h)) = (&s.fitted, s.small_size()) else {
        return;
    };
    let mask = original.as_ref().unwrap_or(&fitted.mask);
    let image = weave(
        &Cloth {
            w,
            h,
            mask,
            band: s.show_edge.then_some(&fitted.band[..]),
            below: &s.below,
            checker,
            red,
        },
        s.prefs,
    );
    if s.prefs.look == Look::MarchingAnts {
        let mut plane = Plane::new(0);
        plane.write_rect(IRect::new(0, 0, w as i32, h as i32), mask);
        s.ants.update(Some(&plane));
    }
    let options = TextureOptions {
        magnification: egui::TextureFilter::Nearest,
        ..TextureOptions::LINEAR
    };
    match &mut s.texture {
        Some(texture) => texture.set(image, options),
        None => s.texture = Some(ui.ctx().load_texture("refine-veil", image, options)),
    }
    s.redraw = false;
}

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let area = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(area, Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Canvas"));
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, theme::surround());
    veil(app, ui);
    let (Some(s), Some(tab)) = (app.refining.as_mut(), app.tabs.get_mut(app.current)) else {
        return;
    };
    tab.view.area = area;
    tab.view.pixels_per_point = ui.ctx().pixels_per_point();
    let size = (tab.doc.width, tab.doc.height);
    if tab.view.fit_pending {
        tab.view.fit(size.0, size.1);
    }
    let tool = match s.tool {
        Brushing::Hand => Tool::Hand,
        Brushing::Zoom => Tool::Zoom,
        _ => Tool::QuickSelect,
    };
    let prefs = (&app.settings.view, s.pressed, false);
    navigate::apply(ui, &response, &mut tab.view, tool, size, prefs, false);
    let view = tab.view;
    let busy = navigate::is_panning(ui, tool, s.pressed) || tool == Tool::Zoom;
    picture::paint(&painter, view, &app.checker, &tab.cache, (size, &[]));
    if let Some(texture) = &s.texture {
        // The preview may reach a little past the picture when reduced.
        let (w, h) = s.small_size();
        let far = |n: usize, of: usize| of as f32 / (n * s.factor) as f32;
        let (u, v) = (far(w, s.w), far(h, s.h));
        let uv = [pos2(0.0, 0.0), pos2(u, 0.0), pos2(u, v), pos2(0.0, v)];
        let corners = picture::corners(view, size.0, size.1);
        turned::textured(&painter, texture.id(), corners, uv);
    }
    if s.prefs.look == Look::MarchingAnts {
        let mut scaled = view;
        scaled.zoom *= s.factor as f32;
        let by = 1.0 / s.factor as f32;
        scaled.center = pos2(view.center.x * by, view.center.y * by);
        s.ants.draw(&painter, scaled);
    }
    drawing(&painter, view, s);
    if busy {
        return;
    }
    let pressed = s.pressed;
    cursor(ui, &painter, view, s, response.hover_pos());
    for p in input::collect(ui, &response, view, pressed) {
        strokes::pointer(app, ui.ctx(), p);
    }
}

/// What is being drawn right now.
fn drawing(painter: &Painter, view: View, s: &Session) {
    let Some(stroke) = &s.stroke else {
        return;
    };
    let points: Vec<Pos2> = stroke
        .points
        .iter()
        .map(|&(x, y)| view.to_screen(pos2(x, y)))
        .collect();
    if s.tool.is_brush() {
        let color = if stroke.taking {
            Color32::from_rgba_unmultiplied(230, 70, 60, 110)
        } else {
            Color32::from_rgba_unmultiplied(90, 200, 120, 110)
        };
        let wide = Pen::new(s.size * view.scale(), color);
        if points.len() > 1 {
            painter.add(egui::Shape::line(points, wide));
        } else if let Some(&at) = points.first() {
            painter.circle_filled(at, wide.width / 2.0, color);
        }
    } else if s.tool == Brushing::Object {
        if let (Some(a), Some(b)) = (points.first(), points.last()) {
            let corners = [*a, pos2(b.x, a.y), *b, pos2(a.x, b.y)];
            for i in 0..4 {
                overlay::line(painter, corners[i], corners[(i + 1) % 4]);
            }
        }
    } else {
        for pair in points.windows(2) {
            overlay::line(painter, pair[0], pair[1]);
        }
    }
}

fn cursor(ui: &Ui, painter: &Painter, view: View, s: &Session, at: Option<Pos2>) {
    let Some(at) = at else {
        return;
    };
    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    if s.tool.is_brush() {
        let radius = (s.size * view.scale() / 2.0).max(2.0);
        painter.circle_stroke(at, radius, Pen::new(2.5, Color32::from_black_alpha(180)));
        painter.circle_stroke(at, radius, Pen::new(1.0, Color32::WHITE));
        let taking = s.taking != ui.input(|i| i.modifiers.alt);
        let arm = 4.0;
        painter.hline(at.x - arm..=at.x + arm, at.y, (1.0, Color32::WHITE));
        if !taking {
            painter.vline(at.x, at.y - arm..=at.y + arm, (1.0, Color32::WHITE));
        }
    }
}
