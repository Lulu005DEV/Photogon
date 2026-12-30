//! The choices in the Batch and Image Processor window.

use crate::widgets::Slider;
use egui::{ComboBox, DragValue, Ui};
use photogon_core::automate::Clash;

use super::build::{Kind, Out};
use super::{BatchDialog, Mode};
use crate::app::PhotogonApp;

pub(super) fn form(app: &mut PhotogonApp, ui: &mut Ui, d: &mut BatchDialog) {
    sources(app, ui, d);
    ui.separator();
    steps(app, ui, d);
    ui.separator();
    output(app, ui, d);
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("If a file is already there:");
        ComboBox::from_id_salt("batch-clash")
            .selected_text(clash_label(d.clash))
            .show_ui(ui, |ui| {
                for c in [Clash::Number, Clash::Replace, Clash::Skip] {
                    ui.selectable_value(&mut d.clash, c, clash_label(c));
                }
            });
    });
    ui.weak(
        "The pictures a batch starts from are never written over: if a new file \
         would have the same name, a number is added.",
    );
}

fn clash_label(clash: Clash) -> &'static str {
    match clash {
        Clash::Number => "add a number to the new name",
        Clash::Replace => "replace it",
        Clash::Skip => "skip it",
    }
}

fn sources(app: &mut PhotogonApp, ui: &mut Ui, d: &mut BatchDialog) {
    ui.strong("Pictures");
    ui.horizontal(|ui| {
        if ui.button("Choose Folder…").clicked()
            && let Some(folder) = app.picker.open_folder(None)
        {
            d.sources.push(folder);
            d.sources_changed();
        }
        if ui.button("Add Files…").clicked() {
            let files = app.picker.open_several(None);
            d.sources.extend(files);
            d.sources_changed();
        }
        if ui.button("Clear").clicked() {
            d.sources.clear();
            d.sources_changed();
        }
    });
    if ui
        .checkbox(&mut d.subfolders, "Include subfolders")
        .changed()
    {
        d.sources_changed();
    }
    let n = d.files().len();
    ui.label(match n {
        0 if d.sources.is_empty() => "No pictures chosen yet.".to_owned(),
        0 => "No pictures Photogon can open were found there.".to_owned(),
        1 => "1 picture found.".to_owned(),
        n => format!("{n} pictures found."),
    });
}

fn steps(app: &PhotogonApp, ui: &mut Ui, d: &mut BatchDialog) {
    ui.strong("Do this to each picture");
    ui.horizontal(|ui| {
        let actions = &app.settings.actions;
        let name = d
            .action
            .and_then(|i| actions.get(i))
            .map_or("(nothing)", |a| a.name.as_str());
        crate::widgets::ComboBox::from_label("Action")
            .selected_text(name)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut d.action, None, "(nothing)");
                for (i, a) in actions.iter().enumerate() {
                    ui.selectable_value(&mut d.action, Some(i), &a.name);
                }
            });
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut d.fit, "Resize to fit");
        ui.add_enabled_ui(d.fit, |ui| {
            ui.add(
                DragValue::new(&mut d.fit_width)
                    .range(1..=30_000)
                    .suffix(" px wide"),
            );
            ui.add(
                DragValue::new(&mut d.fit_height)
                    .range(1..=30_000)
                    .suffix(" px high"),
            );
        });
    });
    if d.fit {
        ui.weak(
            "Smaller pictures are not enlarged. Adjustments and filters apply to the active layer.",
        );
    }
}

fn output(app: &mut PhotogonApp, ui: &mut Ui, d: &mut BatchDialog) {
    ui.strong("Save");
    match d.mode {
        Mode::Batch => {
            crate::widgets::ComboBox::from_label("File type")
                .selected_text(d.single.kind.label())
                .show_ui(ui, |ui| {
                    for kind in Kind::all() {
                        ui.selectable_value(&mut d.single.kind, kind, kind.label());
                    }
                });
            quality(ui, &mut d.single);
        }
        Mode::Processor => {
            for row in &mut d.rows {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut row.on, format!("Save as {}", short(row.kind)));
                    ui.add_enabled_ui(row.on, |ui| quality(ui, row));
                });
            }
            ui.weak("Each kind goes in a folder of its own, named for it.");
        }
    }
    ui.horizontal(|ui| {
        let here = d.destination.is_none();
        if ui.radio(here, "Next to each original").clicked() {
            d.destination = None;
        }
        let pick = ui.radio(!here, "In one folder");
        if pick.clicked()
            && d.destination.is_none()
            && let Some(folder) = app.picker.open_folder(None)
        {
            d.destination = Some(folder);
        }
    });
    if let Some(folder) = &d.destination {
        ui.weak(folder.display().to_string());
    }
}

fn short(kind: Kind) -> &'static str {
    match kind {
        Kind::Image(_) => kind.folder(),
        Kind::Psd => "Photoshop (PSD)",
        Kind::Project => "Photogon project",
    }
}

fn quality(ui: &mut Ui, out: &mut Out) {
    if out.kind.has_quality() {
        ui.add(Slider::new(&mut out.quality, 1..=100).text("Quality"));
    }
}
