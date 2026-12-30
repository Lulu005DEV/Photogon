//! The right side of New Document.

use egui::{ComboBox, DragValue, TextEdit, Ui};
use photogon_core::Depth;
use photogon_core::cms::Space;
use photogon_core::units::Unit;

use super::{Fill, NewDocument, NewMode};
use crate::app::PhotogonApp;
use crate::color_picker::solid_box;
use crate::icons::{self, Icon};
use crate::panels::named;

const PER_INCH: f32 = 2.54;

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, d: &mut NewDocument) {
    ui.strong("Preset Details");
    let label = ui.label("Name");
    ui.horizontal(|ui| {
        ui.add(TextEdit::singleline(&mut d.name).desired_width(170.0))
            .labelled_by(label.id);
        if ui
            .button("Save Preset")
            .on_hover_text("Keeps this size under Saved, with this name")
            .clicked()
        {
            let name = d.name.trim().to_owned();
            app.settings.new_saved.retain(|s| s.name != name);
            app.settings.new_saved.push(d.saved(name));
            d.tab = 1;
        }
    });
    ui.add_space(4.0);
    size(ui, d);
    ui.add_space(4.0);
    color(ui, d);
    ui.add_space(4.0);
    background(app, ui, d);
    ui.collapsing("Advanced Options", |ui| advanced(ui, d));
    let (w, h) = d.pixels();
    let bytes = w as usize * h as usize * d.depth.bytes_per_pixel();
    ui.weak(format!(
        "{w} × {h} pixels, {} per layer",
        crate::shell::status::bytes(bytes)
    ));
}

fn size(ui: &mut Ui, d: &mut NewDocument) {
    let decimals = if d.unit == Unit::Pixels { 0 } else { 3 };
    let field = |ui: &mut Ui, value: &mut f64, id: egui::Id| {
        let number = DragValue::new(value)
            .range(0.0..=1.0e6)
            .max_decimals(decimals);
        ui.add_sized([110.0, 22.0], number).labelled_by(id);
    };
    let label = ui.label("Width");
    ui.horizontal(|ui| {
        field(ui, &mut d.width, label.id);
        let mut unit = d.unit;
        let combo = ComboBox::from_id_salt("new-unit")
            .selected_text(unit.label())
            .show_ui(ui, |ui| {
                for u in Unit::ALL {
                    ui.selectable_value(&mut unit, u, u.label());
                }
            });
        named::combo(combo.response, "Unit");
        if unit != d.unit {
            d.change_unit(unit);
        }
    });
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            let label = ui.label("Height");
            field(ui, &mut d.height, label.id);
        });
        ui.vertical(|ui| {
            ui.label("Orientation");
            ui.horizontal(|ui| {
                let wide = d.width > d.height;
                for (icon, tip, to) in [
                    (Icon::Portrait, "Portrait", false),
                    (Icon::Landscape, "Landscape", true),
                ] {
                    if icons::button(ui, icon, tip, wide == to, 24.0).clicked() {
                        d.turn(to);
                    }
                }
            });
        });
        ui.vertical(|ui| {
            ui.label("");
            ui.checkbox(&mut d.artboards, "Artboards")
                .on_hover_text("The picture starts as a page of its own, beside which others fit");
        });
    });
    let label = ui.label("Resolution");
    ui.horizontal(|ui| {
        let by = if d.per_cm { PER_INCH } else { 1.0 };
        let mut shown = d.dpi / by;
        let number = DragValue::new(&mut shown)
            .range(1.0 / by..=100_000.0 / by)
            .max_decimals(3);
        let field = ui.add_sized([110.0, 22.0], number).labelled_by(label.id);
        if field.changed() {
            d.dpi = shown * by;
        }
        let name = |cm: bool| {
            if cm {
                "Pixels/Centimeter"
            } else {
                "Pixels/Inch"
            }
        };
        let combo = ComboBox::from_id_salt("new-per")
            .selected_text(name(d.per_cm))
            .show_ui(ui, |ui| {
                for cm in [false, true] {
                    ui.selectable_value(&mut d.per_cm, cm, name(cm));
                }
            });
        named::combo(combo.response, "Resolution unit");
    });
}

fn color(ui: &mut Ui, d: &mut NewDocument) {
    ui.label("Color Mode");
    ui.horizontal(|ui| {
        let combo = ComboBox::from_id_salt("new-mode")
            .width(140.0)
            .selected_text(d.mode.label())
            .show_ui(ui, |ui| {
                for (mode, label) in NewMode::ALL {
                    ui.add_enabled_ui(mode.goes_with(d.depth), |ui| {
                        ui.selectable_value(&mut d.mode, mode, label)
                            .on_disabled_hover_text("Not with 32 bits per channel");
                    });
                }
            });
        named::combo(combo.response, "Color Mode");
        let combo = ComboBox::from_id_salt("new-depth")
            .selected_text(format!("{} bit", d.depth.bits()))
            .show_ui(ui, |ui| {
                for depth in Depth::ALL {
                    ui.add_enabled_ui(d.mode.goes_with(depth), |ui| {
                        ui.selectable_value(&mut d.depth, depth, depth.label())
                            .on_disabled_hover_text("Not in this color mode");
                    });
                }
            });
        named::combo(combo.response, "Bit depth");
    });
}

fn background(app: &PhotogonApp, ui: &mut Ui, d: &mut NewDocument) {
    ui.label("Background Contents");
    ui.horizontal(|ui| {
        let now = Fill::ALL.iter().find(|f| f.0 == d.fill);
        let combo = ComboBox::from_id_salt("new-fill")
            .width(140.0)
            .selected_text(now.map_or("", |f| f.1))
            .show_ui(ui, |ui| {
                for (fill, label) in Fill::ALL {
                    ui.selectable_value(&mut d.fill, fill, label);
                }
            });
        named::combo(combo.response, "Background Contents");
        // The box shows the color; choosing one there makes it Custom.
        let mut shown = match d.fill {
            Fill::White | Fill::Transparent => [255; 4],
            Fill::Black => [0, 0, 0, 255],
            Fill::Foreground => app.foreground,
            Fill::Background => app.background,
            Fill::Custom => d.custom,
        };
        if solid_box(ui, "Custom background color", &mut shown).changed() {
            (d.fill, d.custom) = (Fill::Custom, shown);
        }
    });
}

fn advanced(ui: &mut Ui, d: &mut NewDocument) {
    ui.label("Color Profile");
    let combo = ComboBox::from_id_salt("new-profile")
        .width(220.0)
        .selected_text(d.profile.description())
        .show_ui(ui, |ui| {
            for listed in crate::color_settings::all_profiles() {
                if listed.profile.space() != Space::Rgb {
                    continue;
                }
                let (name, profile) = (listed.name, listed.profile);
                let here = name == d.profile.description();
                if ui.selectable_label(here, name).clicked() {
                    d.profile = profile;
                }
            }
        });
    named::combo(combo.response, "Color Profile");
    ui.label("Pixel Aspect Ratio");
    ui.weak("Square Pixels (the only kind Photogon has)");
}
