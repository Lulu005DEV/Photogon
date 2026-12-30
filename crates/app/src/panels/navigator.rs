//! The Navigator: a small picture of the whole document with a box around
//! what the canvas shows now. Click or drag in it to move the view.

use crate::widgets::Slider;
use egui::{Color32, DragValue, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

use crate::app::PhotogonApp;
use crate::canvas::view::{MAX_ZOOM, MIN_ZOOM, View};

const MAX_HEIGHT: f32 = 170.0;

/// The mapping the thumbnail draws with: the whole document inside `area`.
fn thumb_view(doc_size: (u32, u32), area: Rect, ppp: f32) -> View {
    let w = doc_size.0 as f32;
    let h = doc_size.1 as f32;
    let mut view = View::new(doc_size.0, doc_size.1);
    view.area = area;
    view.pixels_per_point = ppp;
    view.zoom = area.width() / w * ppp;
    view.center = pos2(w / 2.0, h / 2.0);
    view.fit_pending = false;
    view
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let checker = app.checker.texture.id();
    let ppp = ui.ctx().pixels_per_point();
    let [r, g, b] = app.settings.panels.navigator_box;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        ui.weak("No document");
        return;
    };
    let (w, h) = (tab.doc.width as f32, tab.doc.height as f32);
    let fit = (ui.available_width().max(60.0) / w).min(MAX_HEIGHT / h);
    let size = vec2(w * fit, h * fit).max(vec2(8.0, 8.0));
    let (rect, response) = ui
        .vertical_centered(|ui| ui.allocate_exact_size(size, Sense::click_and_drag()))
        .inner;
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Navigator view"));
    let thumb = thumb_view((tab.doc.width, tab.doc.height), rect, ppp);
    let painter = ui.painter_at(rect);
    painter.image(
        checker,
        rect,
        Rect::from_min_size(pos2(0.0, 0.0), rect.size() / 12.0),
        Color32::WHITE,
    );
    tab.cache.draw(&painter, thumb);
    // The box: what the canvas shows, drawn turned if the view is turned.
    let area = tab.view.area;
    let corners = [
        area.left_top(),
        area.right_top(),
        area.right_bottom(),
        area.left_bottom(),
    ]
    .map(|p| thumb.to_screen(tab.view.to_doc(p)));
    painter.add(Shape::closed_line(
        corners.to_vec(),
        Stroke::new(1.5, Color32::from_rgb(r, g, b)),
    ));
    if let Some(at) = response
        .interact_pointer_pos()
        .filter(|_| response.clicked() || response.dragged())
    {
        let spot = thumb.to_doc(at);
        tab.view.center = pos2(spot.x.clamp(0.0, w), spot.y.clamp(0.0, h));
    }
    zoom_row(ui, tab);
}

fn zoom_row(ui: &mut Ui, tab: &mut crate::session::Tab) {
    let range = f64::from(MIN_ZOOM * 100.0)..=f64::from(MAX_ZOOM * 100.0);
    let mut percent = f64::from(tab.view.zoom * 100.0);
    let mut changed = false;
    ui.horizontal(|ui| {
        let typed = DragValue::new(&mut percent)
            .range(range.clone())
            .speed(1.0)
            .suffix("%")
            .max_decimals(1);
        changed |= ui.add(typed).on_hover_text("Zoom (type a value)").changed();
        let mut value = percent;
        let slider = ui.add(
            Slider::new(&mut value, range)
                .logarithmic(true)
                .show_value(false),
        );
        slider
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Navigator zoom"));
        if slider.changed() {
            percent = value;
            changed = true;
        }
    });
    if changed {
        let center = tab.view.area.center();
        tab.view.zoom_at(center, percent as f32 / 100.0);
    }
}
