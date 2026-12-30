//! Choosing a custom shape in the options bar.

use egui::{Button, Image, Popup, ScrollArea, Sense, Ui, vec2};

use crate::app::PhotogonApp;
use crate::panels::shapes::picture;
use crate::theme;

const CELL: f32 = 40.0;

pub fn picker(app: &mut PhotogonApp, ui: &mut Ui) {
    let all: Vec<_> = app.shapes.all().cloned().collect();
    let chosen = app.tools.options.shape.custom.clone();
    let now = all.iter().find(|s| s.name == chosen).cloned();
    ui.label("Shape:");
    let (rect, response) = ui.allocate_exact_size(vec2(32.0, 26.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Custom shape"));
    if response.hovered() {
        ui.painter().rect_filled(rect, 4.0, theme::hover());
    }
    if let Some(shape) = &now {
        let texture = picture(app, ui, shape);
        Image::new((texture.id(), rect.size() - vec2(8.0, 4.0)))
            .maintain_aspect_ratio(true)
            .paint_at(ui, rect.shrink2(vec2(4.0, 2.0)));
    }
    let response = response.on_hover_text(format!("Custom shape: {chosen}"));
    Popup::menu(&response).show(|ui| {
        ui.set_width(CELL * 7.0);
        ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            ui.horizontal_wrapped(|ui| {
                for shape in &all {
                    let texture = picture(app, ui, shape);
                    let image = Image::new((texture.id(), vec2(CELL - 10.0, CELL - 10.0)));
                    let button = Button::image(image)
                        .selected(shape.name == chosen)
                        .min_size(vec2(CELL, CELL));
                    let cell = ui.add(button).on_hover_text(&shape.name);
                    if cell.clicked() {
                        app.tools.options.shape.custom.clone_from(&shape.name);
                        ui.close();
                    }
                }
            });
        });
    });
    let starter = app.shapes.is_starter(&chosen);
    let tip = "Removes a shape you saved. The shapes that come with Photogon stay.";
    let delete = ui
        .add_enabled(!starter, Button::new("Delete shape"))
        .on_hover_text(tip)
        .on_disabled_hover_text(tip);
    if delete.clicked() {
        app.shapes.remove(&chosen);
        if let Some(first) = app.shapes.all().next() {
            app.tools.options.shape.custom = first.name.clone();
        }
        if let Some(note) = app.shapes.write() {
            app.status = note;
        }
    }
}
