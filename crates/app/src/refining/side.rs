//! The settings at the right of Select and Mask.

use crate::widgets::Slider;
use egui::{Button, CollapsingHeader, ComboBox, ScrollArea, Ui};

use super::{Look, Output, Session};
use crate::app::PhotogonApp;

fn slider(
    ui: &mut Ui,
    name: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    unit: &str,
) -> bool {
    ui.horizontal(|ui| {
        let left = egui::Layout::left_to_right(egui::Align::Center);
        let label = ui
            .allocate_ui_with_layout(egui::vec2(70.0, 18.0), left, |ui| {
                ui.set_min_width(70.0);
                ui.label(name)
            })
            .inner;
        ui.spacing_mut().slider_width = 100.0;
        ui.add(Slider::new(value, range).suffix(unit).max_decimals(1))
            .labelled_by(label.id)
            .changed()
    })
    .inner
}

fn section(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) {
    CollapsingHeader::new(name).default_open(true).show(ui, add);
    ui.separator();
}

fn view(s: &mut Session, ui: &mut Ui) {
    let before = (s.prefs.look, s.show_edge, s.show_original);
    let shown = Look::ALL.iter().find(|l| l.0 == s.prefs.look);
    ui.horizontal(|ui| {
        let label = ui.label("View");
        ComboBox::from_id_salt("refine-look")
            .selected_text(shown.map_or("", |l| l.1))
            .width(150.0)
            .show_ui(ui, |ui| {
                for (look, name) in Look::ALL {
                    ui.selectable_value(&mut s.prefs.look, look, name);
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text("F goes to the next one");
    });
    ui.checkbox(&mut s.show_edge, "Show Edge")
        .on_hover_text("Only the band that is fitted to the picture (J)");
    ui.checkbox(&mut s.show_original, "Show Original")
        .on_hover_text("The selection as it was (P)");
    let mut none = 100.0;
    let can = s.prefs.opacity_mut().is_some();
    ui.add_enabled_ui(can, |ui| {
        let value = s.prefs.opacity_mut().unwrap_or(&mut none);
        if slider(ui, "Opacity", value, 0.0..=100.0, "%") {
            s.redraw = true;
        }
    });
    s.redraw |= before != (s.prefs.look, s.show_edge, s.show_original);
}

fn edge(s: &mut Session, ui: &mut Ui) {
    let mut changed = slider(ui, "Radius", &mut s.prefs.radius, 0.0..=250.0, " px");
    changed |= ui
        .checkbox(&mut s.prefs.smart, "Smart Radius")
        .on_hover_text("Narrow along crisp edges, wide along soft ones")
        .changed();
    if changed {
        s.changed();
    }
}

fn global(s: &mut Session, ui: &mut Ui) {
    let p = &mut s.prefs;
    let mut changed = slider(ui, "Smooth", &mut p.smooth, 0.0..=100.0, "");
    changed |= slider(ui, "Feather", &mut p.feather, 0.0..=250.0, " px");
    changed |= slider(ui, "Contrast", &mut p.contrast, 0.0..=100.0, "%");
    changed |= slider(ui, "Shift Edge", &mut p.shift, -100.0..=100.0, "%");
    if changed {
        s.changed();
    }
    ui.horizontal(|ui| {
        if ui.button("Clear Selection").clicked() {
            s.clear();
        }
        if ui.button("Invert").clicked() {
            s.invert();
        }
        if ui.add_enabled(s.can_undo(), Button::new("Undo")).clicked() {
            s.undo();
        }
    });
}

fn output(s: &mut Session, ui: &mut Ui) {
    let p = &mut s.prefs;
    let tick = ui.checkbox(&mut p.decontaminate, "Decontaminate Colors (basic)");
    tick.on_hover_text(
        "Gives the soft edge the color of the subject beside it. The result has to be a new \
         layer or document. Not shown in the preview.",
    );
    ui.add_enabled_ui(p.decontaminate, |ui| {
        slider(ui, "Amount", &mut p.amount, 0.0..=100.0, "%");
    });
    if p.decontaminate && !p.output.is_new() {
        p.output = Output::NewLayerMask;
    }
    let shown = Output::ALL.iter().find(|o| o.0 == p.output);
    let label = ui.label("Output To");
    ComboBox::from_id_salt("refine-output")
        .selected_text(shown.map_or("", |o| o.1))
        .width(ui.available_width() - 8.0)
        .truncate()
        .show_ui(ui, |ui| {
            for (output, name) in Output::ALL {
                let can = output.is_new() || !p.decontaminate;
                let row = Button::selectable(p.output == output, name);
                if ui.add_enabled(can, row).clicked() {
                    p.output = output;
                }
            }
        })
        .response
        .labelled_by(label.id);
    ui.checkbox(&mut p.remember, "Remember Settings");
}

/// The panel. Some(true) is OK, Some(false) Cancel.
pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui) -> Option<bool> {
    let s = app.refining.as_mut()?;
    let mut choice = None;
    let room = (ui.available_height() - 44.0).max(80.0);
    ScrollArea::vertical()
        .id_salt("refine-side")
        .max_height(room)
        .min_scrolled_height(room)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            section(ui, "View Mode", |ui| view(s, ui));
            section(ui, "Edge Detection", |ui| edge(s, ui));
            section(ui, "Global Refinements", |ui| global(s, ui));
            section(ui, "Output Settings", |ui| output(s, ui));
            ui.weak(
                "Basic: edges are found by color and contrast (classical matting), not by a \
                 trained model. Hair the color of what is behind it is lost. Refine Hair, \
                 above, uses a model.",
            );
        });
    ui.separator();
    ui.horizontal(|ui| {
        if ui.button("OK").clicked() {
            choice = Some(true);
        }
        if ui.button("Cancel").clicked() {
            choice = Some(false);
        }
    });
    choice
}
