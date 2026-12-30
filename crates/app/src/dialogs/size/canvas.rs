//! Canvas Size: the size now, the new size, the anchor and the color.

use egui::{ComboBox, Grid, Sense, Stroke, Ui, vec2};
use photogon_core::units::Unit;

use super::{Extension, SizeDialog};
use crate::app::PhotogonApp;
use crate::color_picker::solid_box;
use crate::theme;

const EXTENSIONS: [(Extension, &str); 6] = [
    (Extension::Foreground, "Foreground"),
    (Extension::Background, "Background"),
    (Extension::White, "White"),
    (Extension::Black, "Black"),
    (Extension::Gray, "Gray"),
    (Extension::Other, "Other…"),
];

const PLACES: [[&str; 3]; 3] = [
    ["top left", "top", "top right"],
    ["left", "center", "right"],
    ["bottom left", "bottom", "bottom right"],
];

impl SizeDialog {
    pub(super) fn canvas_body(&mut self, app: &PhotogonApp, ui: &mut Ui) {
        let (w, h) = self.original;
        ui.strong(format!("Current Size: {}", self.megabytes(self.original)));
        let unit = if self.percent {
            Unit::Pixels
        } else {
            self.unit
        };
        let length = |v: u32| {
            let v = f64::from(v) * unit.per_pixel(f64::from(self.dpi));
            let digits = usize::from(unit != Unit::Pixels) * 2;
            format!("{v:.digits$} {}", unit.short())
        };
        ui.weak(format!("Width: {}    Height: {}", length(w), length(h)));
        ui.add_space(8.0);
        let new = self.megabytes((self.width, self.height));
        ui.strong(format!("New Size: {new}"));
        Grid::new("canvas-size").num_columns(3).show(ui, |ui| {
            self.length_field(ui, "Width", true);
            self.unit_menu(ui, "width");
            ui.end_row();
            self.length_field(ui, "Height", false);
            self.unit_menu(ui, "height");
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut self.relative, "Relative")
                .on_hover_text("Type what to add to the size now, or take off with a minus sign");
            ui.end_row();
        });
        ui.weak(format!("{} × {} pixels", self.width, self.height));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Anchor");
            self.anchor_grid(ui);
        });
        if self.width < w || self.height < h {
            ui.weak("The canvas gets smaller, so what lies past its new edges is cut off.");
        }
        ui.add_space(6.0);
        self.extension_row(app, ui);
    }

    fn extension_row(&mut self, app: &PhotogonApp, ui: &mut Ui) {
        let filled = app.tab().is_some_and(|t| t.doc.background().is_some());
        ui.add_enabled_ui(filled, |ui| {
            ui.horizontal(|ui| {
                let label = ui.label("Canvas extension color");
                let now = EXTENSIONS.iter().find(|e| e.0 == self.extension);
                ComboBox::from_id_salt("extension")
                    .selected_text(now.map_or("", |e| e.1))
                    .show_ui(ui, |ui| {
                        for (value, name) in EXTENSIONS {
                            ui.selectable_value(&mut self.extension, value, name);
                        }
                    })
                    .response
                    .labelled_by(label.id);
                let mut color = self.paper(app);
                if solid_box(ui, "Canvas extension color box", &mut color).changed() {
                    (self.extension, self.other) = (Extension::Other, color);
                }
            });
        })
        .response
        .on_disabled_hover_text(
            "There is no Background layer, so the new canvas is transparent on every layer.",
        );
    }

    /// Nine places. The dot is where the picture stays; arrows point to where
    /// canvas is added, or from where it is taken.
    fn anchor_grid(&mut self, ui: &mut Ui) {
        const CELL: f32 = 24.0;
        let grown = (
            self.width >= self.original.0,
            self.height >= self.original.1,
        );
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            for y in 0..3 {
                ui.horizontal(|ui| {
                    for x in 0..3 {
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(CELL, CELL), Sense::click());
                        let here = self.anchor == (x, y);
                        let name = format!("Anchor {}", PLACES[y as usize][x as usize]);
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(egui::Role::Button, true, here, &name)
                        });
                        let fill = if response.hovered() {
                            theme::hover()
                        } else {
                            theme::surround()
                        };
                        ui.painter().rect_filled(rect, 2.0, fill);
                        let step = (x - self.anchor.0, y - self.anchor.1);
                        if here {
                            ui.painter()
                                .circle_filled(rect.center(), 4.0, theme::accent());
                        } else if step.0.abs() <= 1 && step.1.abs() <= 1 {
                            let out = |d: i32, up: bool| d as f32 * if up { 1.0 } else { -1.0 };
                            let v = vec2(out(step.0, grown.0), out(step.1, grown.1));
                            let v = v.normalized() * 14.0;
                            let line = Stroke::new(1.4, theme::text());
                            ui.painter().arrow(rect.center() - v / 2.0, v, line);
                        }
                        if response.on_hover_text(&name).clicked() {
                            self.anchor = (x, y);
                        }
                    }
                });
            }
        });
    }
}
