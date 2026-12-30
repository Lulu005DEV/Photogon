//! The fields both size dialogs share: lengths in any unit, and resolution.

use egui::{ComboBox, DragValue, Ui};
use photogon_core::doc::{DocInfo, MAX_EDGE};
use photogon_core::units::Unit;

use super::SizeDialog;

impl SizeDialog {
    /// Width or height, as the unit shows it.
    fn shown(&self, pixels: u32, original: u32) -> f64 {
        let (px, was) = (f64::from(pixels), f64::from(original.max(1)));
        let (px, whole) = if self.relative {
            (px - was, 0.0)
        } else {
            (px, 100.0)
        };
        if self.percent {
            return if self.relative {
                px / was * 100.0
            } else {
                px / was * whole
            };
        }
        px * self.unit.per_pixel(f64::from(self.dpi))
    }

    /// Pixels for a typed length.
    fn pixels(&self, value: f64, original: u32) -> u32 {
        let was = f64::from(original);
        let px = if self.percent {
            value / 100.0 * was
        } else {
            value / self.unit.per_pixel(f64::from(self.dpi))
        };
        let px = if self.relative { px + was } else { px };
        px.round().clamp(1.0, f64::from(MAX_EDGE)) as u32
    }

    /// Pixel size follows a typed length, or the resolution does when the
    /// picture is not being resampled.
    pub fn set_length(&mut self, value: f64, width: bool) {
        self.fit = None;
        let ratio = f64::from(self.original.0) / f64::from(self.original.1.max(1));
        let follow = |v: f64| v.round().clamp(1.0, f64::from(MAX_EDGE)) as u32;
        let original = if width {
            self.original.0
        } else {
            self.original.1
        };
        if self.resampling() {
            let px = self.pixels(value, original);
            match (width, self.keep_shape) {
                (true, true) => {
                    self.width = px;
                    self.height = follow(f64::from(px) / ratio);
                }
                (true, false) => self.width = px,
                (false, true) => {
                    self.height = px;
                    self.width = follow(f64::from(px) * ratio);
                }
                (false, false) => self.height = px,
            }
        } else if let Some(inches) = self.unit.inches(value).filter(|i| *i > 0.0) {
            let pixels = if width { self.width } else { self.height };
            self.dpi = DocInfo::clean_dpi((f64::from(pixels) / inches) as f32);
        }
    }

    pub fn set_resolution(&mut self, dpi: f32) {
        self.fit = None;
        let dpi = DocInfo::clean_dpi(dpi);
        if self.resampling() {
            // The printed size stays the same, so the pixels change.
            let scale = dpi / self.dpi;
            let scaled = |v: u32| ((v as f32 * scale).round() as u32).clamp(1, MAX_EDGE);
            (self.width, self.height) = (scaled(self.width), scaled(self.height));
        }
        self.dpi = dpi;
    }

    pub(super) fn length_field(&mut self, ui: &mut Ui, name: &str, width: bool) {
        let label = ui.label(name);
        let (pixels, original) = if width {
            (self.width, self.original.0)
        } else {
            (self.height, self.original.1)
        };
        let mut value = self.shown(pixels, original);
        let whole = !self.percent && self.unit == Unit::Pixels;
        let editable = self.resampling() || (self.unit != Unit::Pixels && !self.percent);
        let least = if self.relative { -1.0e7 } else { 0.0 };
        let field = DragValue::new(&mut value)
            .range(least..=1.0e7)
            .clamp_existing_to_range(false)
            .speed(if whole { 1.0 } else { 0.01 })
            .max_decimals(if whole { 0 } else { 3 });
        let field = ui.add_enabled(editable, field).labelled_by(label.id);
        crate::widgets::offer_first(ui, &field);
        if field.changed() {
            self.set_length(value, width);
        }
    }

    fn unit_name(&self) -> &'static str {
        if self.percent {
            "Percent"
        } else {
            self.unit.label()
        }
    }

    /// Percent and every unit; `id` keeps two menus in one dialog apart.
    pub(super) fn unit_menu(&mut self, ui: &mut Ui, id: &str) {
        ComboBox::from_id_salt(("size-unit", id))
            .selected_text(self.unit_name())
            .width(104.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(self.percent, "Percent").clicked() {
                    self.percent = true;
                }
                for unit in Unit::ALL {
                    let on = !self.percent && self.unit == unit;
                    if ui.selectable_label(on, unit.label()).clicked() {
                        (self.percent, self.unit) = (false, unit);
                    }
                }
            });
    }

    pub(super) fn resolution_field(&mut self, ui: &mut Ui) {
        let label = ui.label("Resolution");
        let per = if self.per_cm { 2.54 } else { 1.0 };
        let mut value = self.dpi / per;
        let field = DragValue::new(&mut value)
            .range(1.0..=100_000.0)
            .max_decimals(2);
        if ui.add(field).labelled_by(label.id).changed() {
            self.set_resolution(value * per);
        }
        let names = ["Pixels/Inch", "Pixels/Centimeter"];
        ComboBox::from_id_salt("resolution-unit")
            .selected_text(names[usize::from(self.per_cm)])
            .width(104.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.per_cm, false, names[0]);
                ui.selectable_value(&mut self.per_cm, true, names[1]);
            });
    }
}
