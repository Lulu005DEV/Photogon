//! Brush Settings: a list of what a brush is made of, each part with a tick
//! box, and beside it the settings of the part you click.

use egui::{Checkbox, CollapsingHeader, Id, Sense, Ui, vec2};
use photogon_core::paint::BrushSettings;

use super::brush_parts::Part;
use super::{brush_pages, brush_tip_page};
use crate::app::PhotogonApp;
use crate::theme;

fn part_key() -> Id {
    Id::unique("brush-settings-part")
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    if app.tools.brush_mut().is_none() {
        ui.weak("Choose the Brush, Pencil or Eraser to change its settings.");
        return;
    }
    let mut part = ui
        .data(|d| d.get_temp::<Part>(part_key()))
        .unwrap_or_default();
    const LIST: f32 = 122.0;
    let row = ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(LIST);
            list(app, ui, &mut part);
        });
        ui.add_space(6.0);
        ui.vertical(|ui| {
            let room = ui.available_width();
            ui.set_width(room);
            ui.spacing_mut().slider_width = (room - 58.0).max(50.0);
            match part {
                Part::Tip => brush_tip_page::show(app, ui),
                other => brush_pages::show(app, ui, other),
            }
        });
    });
    // Drawn, not a separator: that would take all the height there is.
    let r = row.response.rect;
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().vline(r.left() + LIST + 7.0, r.y_range(), line);
    ui.data_mut(|d| d.insert_temp(part_key(), part));
    ui.separator();
    let images = app.tools.images.clone();
    if let Some(brush) = app.tools.brush_mut() {
        super::brush_preview::show(ui, brush, &images);
    }
    CollapsingHeader::new("Brush Presets")
        .default_open(false)
        .show(ui, |ui| super::brush_presets::show(app, ui));
}

fn list(app: &mut PhotogonApp, ui: &mut Ui, part: &mut Part) {
    ui.spacing_mut().item_spacing = vec2(2.0, 1.0);
    for (row, name) in Part::ALL {
        let Some(brush) = app.tools.brush_mut() else {
            return;
        };
        let was = *brush;
        ui.horizontal(|ui| {
            match row.is_on(&was) {
                Some(mut on) => {
                    let tick = ui.add(Checkbox::without_text(&mut on));
                    tick.widget_info(|| {
                        let on = on.into();
                        let mut info = egui::WidgetInfo::labeled(
                            egui::Role::CheckBox,
                            true,
                            format!("Use {name}"),
                        );
                        info.selected = on;
                        info
                    });
                    if tick.changed() {
                        // What it was set to is kept for the next tick.
                        let key = part_key().with(name);
                        let kept = ui.data(|d| d.get_temp::<BrushSettings>(key));
                        if !on {
                            ui.data_mut(|d| d.insert_temp(key, was));
                        }
                        row.switch(brush, on, kept);
                        if on && row.has_page() {
                            *part = row;
                        }
                    }
                }
                None => ui.add_space(22.0),
            }
            if !row.has_page() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(name).size(12.5));
                return;
            }
            let on = *part == row;
            let size = vec2(ui.available_width(), 19.0);
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
            if on || response.hovered() {
                let fill = if on {
                    theme::accent_deep()
                } else {
                    theme::hover()
                };
                ui.painter().rect_filled(rect, 3.0, fill);
            }
            ui.painter().text(
                rect.left_center() + vec2(4.0, 0.0),
                egui::Align2::LEFT_CENTER,
                name,
                egui::FontId::proportional(12.5),
                theme::text(),
            );
            if response.clicked() {
                *part = row;
            }
        });
    }
}
