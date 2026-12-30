//! The File Handling, Export and Performance pages.

use crate::widgets::Slider;
use egui::{Button, ComboBox, Ui};
use photogon_core::io::SaveKind;
use photogon_core::rest;

use super::rows::{number, switch};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};
use crate::settings::{ExportKind, RECENT_LIMIT};

pub fn files(app: &mut PhotogonApp, ui: &mut Ui) {
    let minutes = &mut app.settings.autosave_minutes;
    ui.horizontal(|ui| {
        number(ui, "Autosave every", minutes, 0..=120, " min");
        ui.weak("(0 turns it off)");
    });
    ui.weak(
        "Autosaves are recovery copies in the settings folder. Your own files are not touched.",
    );
    ui.add_space(8.0);
    switch(
        ui,
        &mut app.settings.view.legacy_save_as,
        "Enable legacy \"Save As\"",
        "Save As offers every kind of file. Off: only those that keep layers; Save a Copy has \
         the rest.",
    );
    ui.add_space(8.0);
    formats(app, ui);
    ui.add_space(8.0);
    let max = &mut app.settings.view.recent_max;
    if number(ui, "Open Recent remembers", max, 0..=RECENT_LIMIT, " files") {
        let max = *max;
        app.settings.recent.truncate(max);
    }
    let any = !app.settings.recent.is_empty();
    if ui
        .add_enabled(any, Button::new("Clear Open Recent"))
        .clicked()
    {
        app.settings.recent.clear();
    }
}

/// The kinds of file that Save As and Save a Copy list, in their order.
fn formats(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.strong("File types in Save As and Save a Copy");
    let all = app.settings.save_formats.all();
    let last = all.len() - 1;
    let mut change = None;
    egui::Grid::new("save-formats")
        .num_columns(3)
        .spacing([6.0, 2.0])
        .show(ui, |ui| {
            for (i, &(kind, on)) in all.iter().enumerate() {
                let name = kind.filter().0;
                let mut now = on;
                if ui.checkbox(&mut now, name).changed() {
                    change = Some(Change::Show(kind, now));
                }
                for (can, up, word) in [(i > 0, true, "up"), (i < last, false, "down")] {
                    let icon = if up { Icon::Up } else { Icon::Down };
                    ui.add_enabled_ui(can, |ui| {
                        let tip = format!("Move {name} {word}");
                        if icons::button(ui, icon, &tip, false, 18.0).clicked() {
                            change = Some(Change::Move(i, if up { i - 1 } else { i + 1 }));
                        }
                    });
                }
                ui.end_row();
            }
        });
    let formats = &mut app.settings.save_formats;
    match change {
        Some(Change::Show(kind, on)) => formats.show(kind, on),
        Some(Change::Move(from, to)) => formats.move_to(from, to),
        None => {}
    }
    ui.weak("The type a picture has already comes first in the list all the same.");
}

enum Change {
    Show(SaveKind, bool),
    Move(usize, usize),
}

pub fn export(app: &mut PhotogonApp, ui: &mut Ui) {
    let quick = &mut app.settings.quick_export;
    ui.horizontal(|ui| {
        let label = ui.label("Quick Export file type");
        ComboBox::from_id_salt("quick-export-kind")
            .height(420.0)
            .selected_text(quick.kind.label())
            .show_ui(ui, |ui| {
                for kind in ExportKind::ALL {
                    ui.selectable_value(&mut quick.kind, kind, kind.label());
                }
            })
            .response
            .labelled_by(label.id);
    });
    if quick.kind.is_webp() {
        ui.checkbox(&mut quick.lossless, "Quick Export WebP lossless");
    }
    if quick.kind.has_quality(quick.lossless) {
        ui.add(Slider::new(&mut quick.quality, 1..=100).text("Quick Export quality"));
    }
    ui.add_space(6.0);
    switch(
        ui,
        &mut quick.ask,
        "Ask for a file name every time",
        "Off: the file is written next to the saved document, with the same name. An older file \
         of that name is replaced.",
    );
}

fn gigabytes(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / f64::from(1 << 30))
}

/// How much memory pictures may take, and the disk for what is over it.
fn memory(app: &mut PhotogonApp, ui: &mut Ui) {
    let all = crate::memory::installed();
    ui.strong("Memory Usage");
    let m = &mut app.settings.memory;
    ui.add(
        Slider::new(&mut m.percent, 10..=95)
            .text("Let Photogon Use")
            .suffix("%"),
    );
    ui.weak(format!(
        "{} of {}. Pictures hold {} now.",
        gigabytes(m.limit()),
        gigabytes(all),
        gigabytes(rest::in_memory() as u64)
    ));
    ui.add_space(8.0);
    ui.strong("Scratch Disk");
    ui.weak(
        "When that is not enough, the history and the pictures of other tabs move to a file on \
         this disk, and come back when they are needed. Choose your fastest disk with room.",
    );
    ui.horizontal(|ui| {
        ui.label(app.settings.memory.folder().display().to_string());
        if ui.button("Choose…").clicked()
            && let Some(folder) = app.picker.open_folder(None)
        {
            app.settings.memory.scratch = Some(folder);
            app.follow_scratch_folder();
        }
        let own = app.settings.memory.scratch.is_none();
        if ui.add_enabled(!own, Button::new("Reset")).clicked() {
            app.settings.memory.scratch = None;
        }
    });
    ui.weak(format!("In use there: {}", gigabytes(rest::in_use())));
}

pub fn performance(app: &mut PhotogonApp, ui: &mut Ui) {
    let limit = &mut app.settings.history_limit;
    if number(ui, "Undo steps kept", limit, 5..=1000, "") {
        app.apply_history_limit();
    }
    ui.weak("The steps in the History panel. More steps use more memory.");
    ui.add_space(8.0);
    if let Some(tab) = app.tab() {
        let tiles = tab.history.stored_tiles();
        ui.label(format!(
            "{}: {} steps, {tiles} tiles kept for undo",
            tab.name,
            tab.history.labels().count()
        ));
    }
    ui.add_space(8.0);
    ui.separator();
    memory(app, ui);
}
