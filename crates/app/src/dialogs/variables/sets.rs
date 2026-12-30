//! The data sets half of the Variables window.

use egui::{Context, ScrollArea};
use photogon_core::automate::{apply_set, export_sets, import_table, parse_csv};
use photogon_core::io::Options;

use super::VariablesDialog;
use crate::app::PhotogonApp;
use crate::settings::ExportKind;

pub(super) fn sets(
    app: &mut PhotogonApp,
    ctx: &Context,
    ui: &mut egui::Ui,
    d: &mut VariablesDialog,
) {
    ui.strong("Data sets");
    let names: Vec<String> = app
        .tab()
        .map(|t| {
            t.doc
                .extras
                .variables
                .sets
                .iter()
                .map(|s| s.name.clone())
                .collect()
        })
        .unwrap_or_default();
    if names.is_empty() {
        ui.weak("None yet. Load a CSV file: its first row names the variables, each row after it is a data set.");
    }
    ScrollArea::vertical()
        .max_height(140.0)
        .min_scrolled_height(140.0)
        .show(ui, |ui| {
            for (i, name) in names.iter().enumerate() {
                if ui
                    .selectable_label(d.chosen == Some(i), format!("{}. {name}", i + 1))
                    .clicked()
                {
                    d.chosen = Some(i);
                }
            }
        });
    ui.checkbox(&mut d.replace, "Loading replaces the data sets there are");
    ui.horizontal_wrapped(|ui| {
        if ui.button("Load CSV…").clicked() {
            load(app, d);
        }
        let chosen = d.chosen.filter(|i| *i < names.len());
        let apply = egui::Button::new("Apply Data Set");
        if ui.add_enabled(chosen.is_some(), apply).clicked()
            && let Some(i) = chosen
        {
            apply_chosen(app, ctx, i);
        }
        if ui
            .add_enabled(chosen.is_some(), egui::Button::new("Delete Data Set"))
            .clicked()
            && let (Some(i), Some(tab)) = (chosen, app.tabs.get_mut(app.current))
        {
            tab.edit("Delete Data Set", |doc| {
                doc.extras.variables.sets.remove(i);
            });
            d.chosen = None;
        }
    });
    export(app, ctx, ui, d, !names.is_empty());
}

fn load(app: &mut PhotogonApp, d: &mut VariablesDialog) {
    let Some(path) = app
        .picker
        .open_kind(None, &[("Table (CSV)", &["csv", "txt"])])
    else {
        return;
    };
    let table = std::fs::read_to_string(&path)
        .map_err(|e| format!("Could not read the file: {e}"))
        .and_then(|t| parse_csv(&t));
    let (Ok(table), Some(tab)) = (&table, app.tabs.get_mut(app.current)) else {
        d.note = table.err().unwrap_or_default();
        return;
    };
    let mut notes = Vec::new();
    let before = tab.doc.extras.variables.sets.len();
    tab.edit("Load Data Sets", |doc| {
        notes = import_table(&mut doc.extras.variables, table, d.replace);
    });
    let added = tab
        .doc
        .extras
        .variables
        .sets
        .len()
        .saturating_sub(if d.replace { 0 } else { before });
    notes.insert(0, format!("{added} data set(s) in the file."));
    d.note = notes.join(" ");
}

fn apply_chosen(app: &mut PhotogonApp, ctx: &Context, index: usize) {
    let Some(set) = app
        .tab()
        .and_then(|t| t.doc.extras.variables.sets.get(index).cloned())
    else {
        return;
    };
    let fonts = app.fonts.clone();
    app.edit_job_try(ctx, "Apply Data Set", move |doc| {
        Ok(apply_set(doc, &set, &fonts.shared()))
    });
}

fn export(
    app: &mut PhotogonApp,
    ctx: &Context,
    ui: &mut egui::Ui,
    d: &mut VariablesDialog,
    any: bool,
) {
    ui.horizontal(|ui| {
        crate::widgets::ComboBox::from_label("File type")
            .selected_text(d.export.label())
            .show_ui(ui, |ui| {
                for k in ExportKind::ALL {
                    ui.selectable_value(&mut d.export, k, k.label());
                }
            });
        let button = egui::Button::new("Export a File for Each Data Set…");
        if ui.add_enabled(any, button).clicked() {
            export_files(app, ctx, d);
        }
    });
}

fn export_files(app: &mut PhotogonApp, ctx: &Context, d: &mut VariablesDialog) {
    let Some(tab) = app.tab() else {
        return;
    };
    let doc = tab.doc.clone();
    let stem = tab
        .name
        .rsplit_once('.')
        .map_or(tab.name.as_str(), |(s, _)| s)
        .to_owned();
    let kind = d.export;
    let Some(path) = app.picker.save(
        None,
        &format!("{stem}.{}", kind.filter().1[0]),
        &[kind.filter()],
    ) else {
        return;
    };
    let folder = path
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("data")
        .to_owned();
    let (fonts, format) = (app.fonts.clone(), kind.format(90, false));
    app.jobs.spawn(ctx, "Export data sets", move || {
        let result = export_sets(
            &doc,
            &fonts.shared(),
            &folder,
            &stem,
            format,
            Options::default(),
        );
        Box::new(move |app: &mut PhotogonApp| {
            app.status = match result {
                Ok(done) => format!(
                    "Wrote {} file(s) to {}. {}",
                    done.files.len(),
                    folder.display(),
                    done.notes.join(" ")
                ),
                Err(why) => format!("Export data sets stopped: {why}."),
            };
        })
    });
}
