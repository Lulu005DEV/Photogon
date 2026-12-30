//! Run Script: a Photogon script (in the Rhai language) on the open picture.

use std::collections::BTreeMap;

use egui::{Context, ScrollArea, TextEdit, TextStyle};
use photogon_core::automate::{Run, Step, check_script, run_script};

use super::{Outcome, modal};
use crate::app::PhotogonApp;

const EXAMPLE: &str = "// A Photogon script. Lines that start with // are notes.\n\
// Make the picture fit inside 1200 x 1200 pixels (smaller ones stay as they are):\n\
fit(1200, 1200);\n\
// Add a little contrast: brightness_contrast(brightness, contrast)\n\
brightness_contrast(0, 15);\n\
log(\"Now \" + width() + \" x \" + height() + \" pixels\");\n";

const FUNCTIONS: &str = "\
width()  height()  layer_count()      sizes, as whole numbers
resize(w, h)   fit(w, h)              Image Size; fit inside a box (never enlarges)
turn(\"clockwise\" | \"counter\" | \"half\" | \"flip_h\" | \"flip_v\")
flatten()
brightness_contrast(b, c)   black_white()   hue_saturation(h, s, l)
blur(radius)   sharpen(amount)        on the active layer
step(\"{...}\")                         any step, as an actions file writes it
set_text(\"Layer\", \"words\")   set_visible(\"Layer\", true)
variable(\"name\")   has_variable(\"name\")   the chosen data set's value
log(\"text\")                           a note shown when the script ends

The Rhai language adds let, if, for, while, fn, strings, arrays and maps.
A script cannot read or write files, and stops after 120 seconds.";

pub struct ScriptDialog {
    pub text: String,
    /// The data set whose values `variable(\"name\")` reads.
    pub set: Option<usize>,
    pub note: String,
    pub ok: bool,
}

impl ScriptDialog {
    pub fn new(app: &PhotogonApp) -> Self {
        let last = &app.workspace.automation.script;
        Self {
            text: if last.trim().is_empty() {
                EXAMPLE.to_owned()
            } else {
                last.clone()
            },
            set: None,
            note: String::new(),
            ok: true,
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut ScriptDialog) -> Outcome {
    let sets: Vec<String> = app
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
    let (mut run, mut check, mut load, mut save) = (false, false, false, false);
    let mut close = false;
    let closed = modal(ctx, 600.0, |ui| {
        ui.heading("Run Script");
        ui.weak("Changes the open picture as one undo step. Not Photoshop's scripting: Photogon scripts have their own functions.");
        ScrollArea::vertical()
            .max_height(300.0)
            .min_scrolled_height(300.0)
            .show(ui, |ui| {
                let edit = TextEdit::multiline(&mut d.text)
                    .font(TextStyle::Monospace)
                    .code_editor();
                ui.add(
                    edit.desired_rows(14)
                        .desired_width(f32::INFINITY)
                        .lock_focus(true),
                );
            });
        ui.collapsing("Functions", |ui| {
            ui.label(egui::RichText::new(FUNCTIONS).monospace());
        });
        if !sets.is_empty() {
            let name = d
                .set
                .and_then(|i| sets.get(i))
                .map_or("(none)", String::as_str);
            crate::widgets::ComboBox::from_label("Data set for variable()")
                .selected_text(name)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut d.set, None, "(none)");
                    for (i, n) in sets.iter().enumerate() {
                        ui.selectable_value(&mut d.set, Some(i), n);
                    }
                });
        }
        if !d.note.is_empty() {
            let colour = if d.ok {
                ui.visuals().text_color()
            } else {
                ui.visuals().error_fg_color
            };
            ui.colored_label(colour, &d.note);
        }
        ui.horizontal(|ui| {
            run = ui.button("Run").clicked();
            check = ui
                .button("Check")
                .on_hover_text("Look for mistakes without running")
                .clicked();
            load = ui.button("Open…").clicked();
            save = ui.button("Save…").clicked();
            close = ui.button("Close").clicked();
        });
    });
    if check {
        let found = check_script(&d.text);
        d.ok = found.is_ok();
        d.note = found
            .err()
            .unwrap_or_else(|| "No mistakes found.".to_owned());
    }
    if load {
        open_file(app, d);
    }
    if save {
        save_file(app, d);
    }
    if run {
        if let Err(why) = check_script(&d.text) {
            (d.ok, d.note) = (false, why);
            return Outcome::Keep;
        }
        run_it(app, ctx, d);
        return Outcome::Close;
    }
    if closed || close {
        Outcome::Close
    } else {
        Outcome::Keep
    }
}

fn run_it(app: &mut PhotogonApp, ctx: &Context, d: &ScriptDialog) {
    app.workspace.automation.script = d.text.clone();
    app.record(Step::Script(d.text.clone()));
    let vars: BTreeMap<String, String> = d
        .set
        .and_then(|i| app.tab()?.doc.extras.variables.sets.get(i).cloned())
        .map(|s| s.values)
        .unwrap_or_default();
    let (fonts, source) = (app.fonts.clone(), d.text.clone());
    app.edit_job_try(ctx, "Run Script", move |doc| {
        let shared = fonts.shared();
        let with = Run {
            fonts: &shared,
            vars: &vars,
            cancel: None,
        };
        run_script(&source, doc, &with)
    });
}

const KINDS: &[(&str, &[&str])] = &[("Photogon script", &["rhai", "txt"])];

fn open_file(app: &mut PhotogonApp, d: &mut ScriptDialog) {
    let Some(path) = app.picker.open_kind(None, KINDS) else {
        return;
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            d.text = text;
            (d.ok, d.note) = (true, String::new());
        }
        Err(e) => (d.ok, d.note) = (false, format!("Could not read the file: {e}")),
    }
}

fn save_file(app: &mut PhotogonApp, d: &mut ScriptDialog) {
    let Some(path) = app.picker.save(None, "Script.rhai", KINDS) else {
        return;
    };
    match std::fs::write(&path, &d.text) {
        Ok(()) => (d.ok, d.note) = (true, "Saved.".to_owned()),
        Err(e) => (d.ok, d.note) = (false, format!("Could not save the file: {e}")),
    }
}
