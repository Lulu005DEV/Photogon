//! Variables: tie a name to a text layer or to a layer's visibility, load
//! data sets from a CSV file, and apply them or write a file for each.

use egui::{ComboBox, Context, TextEdit};
use photogon_core::LayerId;
use photogon_core::doc::{Bind, LayerKind};

mod sets;

use super::{Outcome, modal};
use crate::app::PhotogonApp;
use crate::settings::ExportKind;

pub struct VariablesDialog {
    name: String,
    kind: Bind,
    layer: Option<LayerId>,
    pub(super) chosen: Option<usize>,
    pub(super) replace: bool,
    pub(super) export: ExportKind,
    pub(super) note: String,
}

impl VariablesDialog {
    pub fn new(_app: &PhotogonApp) -> Self {
        Self {
            name: String::new(),
            kind: Bind::Text,
            layer: None,
            chosen: None,
            replace: true,
            export: ExportKind::Png,
            note: String::new(),
        }
    }
}

fn kind_label(kind: Bind) -> &'static str {
    match kind {
        Bind::Text => "Text replacement",
        Bind::Visible => "Visibility",
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut VariablesDialog) -> Outcome {
    let mut done = false;
    let closed = modal(ctx, 600.0, |ui| {
        ui.heading("Variables");
        ui.weak("A variable changes the words of a text layer, or shows or hides a layer, from a row of a table.");
        define(app, ui, d);
        ui.separator();
        sets::sets(app, ctx, ui, d);
        if !d.note.is_empty() {
            ui.label(&d.note);
        }
        done = ui.button("Close").clicked();
    });
    if done || closed {
        Outcome::Close
    } else {
        Outcome::Keep
    }
}

fn define(app: &mut PhotogonApp, ui: &mut egui::Ui, d: &mut VariablesDialog) {
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    ui.strong("Variables");
    let rows: Vec<(String, Bind, String)> = tab
        .doc
        .extras
        .variables
        .bindings
        .iter()
        .map(|b| {
            let layer = tab
                .doc
                .layer(b.layer)
                .map_or("(layer gone)", |l| l.props.name.as_str());
            (b.name.clone(), b.kind, layer.to_owned())
        })
        .collect();
    if rows.is_empty() {
        ui.weak("None yet. Choose a layer below and give the variable a name.");
    }
    for (name, kind, layer) in &rows {
        ui.horizontal(|ui| {
            ui.label(format!("{name}: {} of \"{layer}\"", kind_label(*kind)));
            if ui.small_button("Remove").clicked() {
                let name = name.clone();
                tab.edit("Remove Variable", |doc| doc.extras.variables.remove(&name));
            }
        });
    }
    let layers: Vec<(LayerId, String, bool)> = tab
        .doc
        .layers()
        .map(|l| {
            (
                l.id,
                l.props.name.clone(),
                matches!(l.props.kind, LayerKind::Text(_)),
            )
        })
        .collect();
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(&mut d.name)
                .hint_text("Variable name")
                .desired_width(120.0),
        );
        ComboBox::from_id_salt("variable-kind")
            .selected_text(kind_label(d.kind))
            .show_ui(ui, |ui| {
                for k in [Bind::Text, Bind::Visible] {
                    ui.selectable_value(&mut d.kind, k, kind_label(k));
                }
            });
        let shown = |(_, _, text): &&(LayerId, String, bool)| d.kind == Bind::Visible || *text;
        let name = layers
            .iter()
            .find(|(id, ..)| Some(*id) == d.layer)
            .map_or("Layer", |(_, n, _)| n.as_str());
        ComboBox::from_id_salt("variable-layer")
            .selected_text(name)
            .show_ui(ui, |ui| {
                for (id, n, _) in layers.iter().filter(shown) {
                    ui.selectable_value(&mut d.layer, Some(*id), n);
                }
            });
        if ui
            .add_enabled(d.layer.is_some(), egui::Button::new("Add Variable"))
            .clicked()
            && let Some(layer) = d.layer
        {
            let (name, kind) = (d.name.clone(), d.kind);
            let mut result = Ok(());
            tab.edit("Define Variable", |doc| {
                result = doc.extras.variables.define(&name, kind, layer)
            });
            match result {
                Ok(()) => (d.name.clear(), d.note.clear()),
                Err(why) => (d.note = why, ()),
            };
        }
    });
}
