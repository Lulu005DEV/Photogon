//! Image Size: the preview on the left, the settings on the right.

use egui::{Align, ComboBox, Grid, Layout, Ui, vec2};
use photogon_core::transform::Method;

use super::SizeDialog;
use super::fit::FITS;
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};

impl SizeDialog {
    pub(super) fn image_body(&mut self, app: &PhotogonApp, ui: &mut Ui) {
        ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
            ui.vertical(|ui| {
                ui.set_width(super::preview::SIDE);
                let size = (self.width, self.height);
                let method = if self.resampling() && size != self.original {
                    Some(self.method)
                } else {
                    None
                };
                self.preview.show(app, ui, size, method);
            });
            ui.add_space(12.0);
            ui.vertical(|ui| self.settings(ui));
        });
    }

    fn settings(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let now = self.megabytes((self.width, self.height));
            let was = self.megabytes(self.original);
            ui.label("Image Size:");
            ui.label(if now == was {
                now
            } else {
                format!("{now} (was {was})")
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let response = icons::button(ui, Icon::Gear, "Scale Styles", false, 24.0);
                egui::Popup::menu(&response).show(|ui| {
                    ui.checkbox(&mut self.styles, "Scale Styles")
                        .on_hover_text("Layer styles grow or shrink with the picture");
                });
            });
        });
        ui.weak(format!("{} × {} pixels", self.width, self.height));
        ui.add_space(6.0);
        self.fit_menu(ui);
        ui.add_space(4.0);
        // The first column is where the chain is drawn.
        let mut rows = [egui::Rect::NOTHING; 2];
        Grid::new("size")
            .num_columns(4)
            .min_col_width(22.0)
            .spacing(vec2(8.0, 6.0))
            .show(ui, |ui| {
                rows[0] = ui.label("").rect;
                self.length_field(ui, "Width", true);
                self.unit_menu(ui, "width");
                ui.end_row();
                rows[1] = ui.label("").rect;
                self.length_field(ui, "Height", false);
                self.unit_menu(ui, "height");
                ui.end_row();
                ui.label("");
                self.resolution_field(ui);
                ui.end_row();
            });
        self.chain(ui, rows.map(|r| r.center().y), rows[0].left());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.resample, "Resample")
                .on_hover_text("Off: change the printed size only, keeping every pixel.");
            ui.add_enabled_ui(self.resample, |ui| {
                ComboBox::from_id_salt("resample-method")
                    .selected_text(self.method.label())
                    .width(230.0)
                    .show_ui(ui, |ui| {
                        for (method, name) in Method::ALL {
                            ui.selectable_value(&mut self.method, method, name);
                        }
                    })
                    .response
                    .on_hover_text("How new pixels are worked out from the old ones");
            });
        });
        if !self.resample && (self.width, self.height) != self.original {
            (self.width, self.height) = self.original;
        }
    }

    /// The chain beside Width and Height, with a line to each of them.
    fn chain(&mut self, ui: &mut Ui, rows: [f32; 2], left: f32) {
        let middle = egui::pos2(left + 9.0, (rows[0] + rows[1]) / 2.0);
        let area = egui::Rect::from_center_size(middle, vec2(18.0, 18.0));
        let mut spot = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let tip = "Constrain aspect ratio";
        spot.add_enabled_ui(self.resample, |ui| {
            if icons::button(ui, Icon::Link, tip, self.keep_shape, 18.0).clicked() {
                self.keep_shape = !self.keep_shape;
            }
        });
        let line = egui::Stroke::new(1.0, crate::theme::text_dim());
        for (row, side) in [(rows[0], area.top()), (rows[1], area.bottom())] {
            let to = egui::pos2(middle.x, row);
            let points = [egui::pos2(middle.x, side), to, to + vec2(12.0, 0.0)];
            for pair in points.windows(2) {
                ui.painter().line_segment([pair[0], pair[1]], line);
            }
        }
    }

    fn fit_menu(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let label = ui.label("Fit To");
            let same = (self.width, self.height) == self.original && self.dpi == self.original_dpi;
            let shown = match self.fit {
                Some(i) => FITS[i].name,
                None if same => "Original Size",
                None => "Custom",
            };
            ComboBox::from_id_salt("fit-to")
                .selected_text(shown)
                .width(220.0)
                .height(360.0)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(same, "Original Size").clicked() {
                        self.original_size();
                    }
                    ui.separator();
                    for (i, fit) in FITS.iter().enumerate() {
                        if ui.selectable_label(self.fit == Some(i), fit.name).clicked() {
                            self.fit_to(i);
                        }
                    }
                })
                .response
                .labelled_by(label.id);
        });
    }
}
