//! The Actions panel: record what is done, then play it again on any picture.
//! Actions are Photogon's own; Photoshop `.atn` files cannot be run.

use egui::{Button, Color32, Label, TextEdit, Ui};
use photogon_core::automate::Action;

pub use super::action_files::{load, save};
use super::action_row::{matches, row};
use crate::app::PhotogonApp;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    recorder(app, ui);
    ui.separator();
    list(app, ui);
    ui.separator();
    buttons(app, ui);
}

fn recorder(app: &mut PhotogonApp, ui: &mut Ui) {
    if let Some(recording) = &app.workspace.automation.recording {
        ui.colored_label(
            Color32::from_rgb(230, 80, 70),
            format!("Recording: {} step(s)", recording.steps.len()),
        );
        if ui.button("Stop Recording").clicked() {
            app.stop_recording();
        }
        return;
    }
    let open = app.tab().is_some();
    let mut start = false;
    ui.horizontal(|ui| {
        let name = &mut app.workspace.automation.name;
        ui.add(
            TextEdit::singleline(name)
                .hint_text("Action name")
                .desired_width(120.0),
        );
        let tip = "Writes down what you do in this picture: adjustments, filters, selections, \
                   layers, text and brush strokes. Pasting, gradients and retouching are left \
                   out, and Stop Recording says so.";
        start = ui
            .add_enabled(open, Button::new("Record"))
            .on_hover_text(tip)
            .clicked();
    });
    if start {
        app.start_recording();
    }
}

fn list(app: &mut PhotogonApp, ui: &mut Ui) {
    if app.settings.actions.is_empty() {
        ui.weak("No actions yet. Press Record, make some changes, then Stop Recording.");
        return;
    }
    ui.horizontal(|ui| {
        let search = &mut app.workspace.automation.search;
        let field = TextEdit::singleline(search).hint_text("Search actions");
        let r = ui.add(field.desired_width(ui.available_width() - 8.0));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search actions"));
    });
    let mut samples = std::mem::take(&mut app.workspace.automation.samples);
    let front = app.tab().map(|t| (&t.doc, (t.id, t.history.state())));
    samples.keep_up(ui, front, &app.settings.actions, &app.fonts);
    let auto = &mut app.workspace.automation;
    let mut any = false;
    for (i, action) in app.settings.actions.iter().enumerate() {
        if !matches(action, &auto.search) {
            continue;
        }
        any = true;
        let on = auto.selected == Some(i);
        if row(ui, action, samples.get(i, action), on).clicked() {
            auto.selected = Some(i);
        }
    }
    auto.samples = samples;
    if !any {
        ui.weak("No action matches");
    }
    let Some(chosen) = auto.selected.filter(|i| *i < app.settings.actions.len()) else {
        return;
    };
    details(ui, &mut app.settings.actions[chosen]);
}

/// The description and the steps of the chosen action.
fn details(ui: &mut Ui, action: &mut Action) {
    ui.add_space(4.0);
    let field = TextEdit::multiline(&mut action.description)
        .hint_text("Description")
        .desired_rows(1)
        .desired_width(f32::INFINITY);
    let r = ui.add(field);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Action description"));
    let mut remove = None;
    for (n, step) in action.steps.iter().enumerate() {
        ui.horizontal(|ui| {
            if ui
                .small_button("Remove")
                .on_hover_text("Take this step out")
                .clicked()
            {
                remove = Some(n);
            }
            ui.add(Label::new(format!("{}. {}", n + 1, step.label())).truncate());
        });
    }
    if let Some(n) = remove {
        action.steps.remove(n);
    }
}

/// The chosen action, if there is one.
pub fn chosen(app: &PhotogonApp) -> Option<usize> {
    let auto = &app.workspace.automation;
    auto.selected.filter(|i| *i < app.settings.actions.len())
}

pub fn duplicate(app: &mut PhotogonApp, i: usize) {
    let mut copy = app.settings.actions[i].clone();
    copy.name.push_str(" copy");
    app.settings.actions.insert(i + 1, copy);
    app.workspace.automation.selected = Some(i + 1);
}

pub fn delete(app: &mut PhotogonApp, i: usize) {
    app.settings.actions.remove(i);
    app.workspace.automation.selected = None;
}

fn buttons(app: &mut PhotogonApp, ui: &mut Ui) {
    let chosen = chosen(app);
    ui.horizontal_wrapped(|ui| {
        let tip = "Run every step on the current picture. Undo undoes all of it at once.";
        let ready = chosen.is_some() && app.can_play();
        let play = ui.add_enabled(ready, Button::new("Play"));
        if play.on_hover_text(tip).clicked()
            && let Some(i) = chosen
        {
            let ctx = ui.ctx().clone();
            app.play_action(&ctx, i);
        }
        let typed = !app.workspace.automation.name.trim().is_empty();
        if ui
            .add_enabled(chosen.is_some() && typed, Button::new("Rename"))
            .clicked()
            && let Some(i) = chosen
        {
            let name = std::mem::take(&mut app.workspace.automation.name);
            app.settings.actions[i].name = name.trim().to_owned();
        }
        let any = |ui: &mut Ui, name| {
            ui.add_enabled(chosen.is_some(), Button::new(name))
                .clicked()
        };
        if any(ui, "Duplicate")
            && let Some(i) = chosen
        {
            duplicate(app, i);
        }
        if any(ui, "Delete")
            && let Some(i) = chosen
        {
            delete(app, i);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button("Load Actions…").clicked() {
            load(app);
        }
        let any = !app.settings.actions.is_empty();
        if ui.add_enabled(any, Button::new("Save Actions…")).clicked() {
            save(app);
        }
    });
}
