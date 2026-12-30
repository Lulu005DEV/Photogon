//! The tools at the left of the Content-Aware Fill window and the settings
//! at its right.

use egui::{Button, Ui};
use photogon_core::paint::{Adapt, FillTo, Rotation};

use super::{Area, Kit, Work};
use crate::icons::{self, Icon};
use crate::widgets::{ComboBox, Slider};

const KITS: [(Kit, Icon, &str); 4] = [
    (Kit::Sample, Icon::SelectionBrush, "Sampling Brush Tool (B)"),
    (Kit::Lasso, Icon::Lasso, "Lasso Tool: what is filled (L)"),
    (Kit::Hand, Icon::Hand, "Hand Tool (H)"),
    (Kit::Zoom, Icon::Zoom, "Zoom Tool (Z)"),
];

pub(super) fn tools(ui: &mut Ui, w: &mut Work) {
    ui.add_space(6.0);
    ui.vertical_centered(|ui| {
        for (kit, icon, name) in KITS {
            if icons::button(ui, icon, name, w.kit == kit, 32.0).clicked() {
                w.kit = kit;
            }
        }
        ui.separator();
        if icons::button(ui, Icon::SelAdd, "Add (E)", !w.taking, 28.0).clicked() {
            w.taking = false;
        }
        if icons::button(ui, Icon::SelSub, "Subtract (E)", w.taking, 28.0).clicked() {
            w.taking = true;
        }
    });
}

/// A list to choose from. True when another was chosen.
fn list<T: Copy + PartialEq>(ui: &mut Ui, name: &str, value: &mut T, all: &[(T, &str)]) -> bool {
    let before = *value;
    let shown = all.iter().find(|a| a.0 == before).map_or("", |a| a.1);
    ComboBox::from_label(name)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (v, name) in all {
                ui.selectable_value(value, *v, *name);
            }
        });
    *value != before
}

/// True when Apply was pressed.
pub(super) fn controls(ui: &mut Ui, w: &mut Work) -> bool {
    ui.add_space(4.0);
    if w.kit == Kit::Sample {
        let size = Slider::new(&mut w.size, 1.0..=3000.0).logarithmic(true);
        ui.add(size.max_decimals(0).suffix(" px").text("Brush Size"));
        ui.separator();
    }
    if let Some(by_model) = &mut w.by_model {
        ui.strong("Fill With");
        let kinds = [(true, "The Model (LaMa)"), (false, "Pieces of the Photo")];
        w.stale |= list(ui, "Method", by_model, &kinds);
        ui.separator();
    }
    // The model looks at everything around and changes nothing it copies.
    let pieces = w.by_model != Some(true);
    let all = ui.checkbox(&mut w.how.all_layers, "Sample All Layers");
    w.stale |= all.changed();
    ui.separator();
    ui.add_enabled_ui(pieces, |ui| sampling(ui, w));
    output(ui, w)
}

/// Where pieces come from and how they may change.
fn sampling(ui: &mut Ui, w: &mut Work) {
    ui.strong("Sampling Area Overlay");
    let mut redraw = ui.checkbox(&mut w.overlay, "Show Sampling Area").changed();
    let slider = Slider::new(&mut w.strength, 0.0..=100.0)
        .max_decimals(0)
        .suffix("%");
    redraw |= ui.add(slider.text("Opacity")).changed();
    let kinds = [(false, "Sampling Area"), (true, "Excluded Area")];
    redraw |= list(ui, "Indicates", &mut w.excluded, &kinds);
    w.redraw |= redraw;
    ui.separator();
    ui.strong("Sampling Area Options");
    let before = w.area;
    let mut area = before;
    ui.horizontal(|ui| {
        for (a, name) in [
            (Area::Auto, "Auto"),
            (Area::Rectangular, "Rectangular"),
            (Area::Custom, "Custom"),
        ] {
            ui.selectable_value(&mut area, a, name);
        }
    });
    if area != before {
        w.note_step();
        w.area = area;
        w.taking = area != Area::Custom;
        w.reset_area();
    }
    if ui.button("Reset to Default").clicked() {
        w.note_step();
        w.reset_area();
    }
    ui.separator();
    ui.strong("Fill Settings");
    let adapts = [
        (Adapt::None, "None"),
        (Adapt::Default, "Default"),
        (Adapt::High, "High"),
        (Adapt::VeryHigh, "Very High"),
    ];
    let mut changed = list(ui, "Color Adaptation", &mut w.how.color, &adapts);
    let turns = [
        (Rotation::None, "None"),
        (Rotation::Low, "Low"),
        (Rotation::Medium, "Medium"),
        (Rotation::High, "High"),
        (Rotation::Full, "Full"),
    ];
    changed |= list(ui, "Rotation Adaptation", &mut w.how.rotation, &turns);
    changed |= ui.checkbox(&mut w.how.scale, "Scale").changed();
    changed |= ui.checkbox(&mut w.how.mirror, "Mirror").changed();
    w.stale |= changed;
}

/// True when Apply was pressed.
fn output(ui: &mut Ui, w: &mut Work) -> bool {
    ui.separator();
    ui.strong("Output Settings");
    let outputs = [
        (FillTo::Layer, "Current Layer"),
        (FillTo::NewLayer, "New Layer"),
        (FillTo::Copy, "Duplicate Layer"),
    ];
    list(ui, "Output To", &mut w.to, &outputs);
    ui.add_space(6.0);
    let ready = w.result.is_some() && !w.running && !w.stale;
    ui.add_enabled(ready, Button::new("Apply"))
        .on_hover_text("Fills now and goes on, to fill again")
        .clicked()
}
