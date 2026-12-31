//! The General, Interface, Workspace and History Log pages.

use egui::{Button, Context, Ui};

use super::look;
use super::rows::{choice, switch};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::history_log::Detail;
use crate::settings::Settings;
use crate::settings::view::ReadoutSpot;
use crate::tools::Options;

pub fn general(app: &mut PhotogonApp, ctx: &Context, ui: &mut Ui) {
    ui.weak("Every change shows at once. Cancel puts everything back as it was.");
    ui.add_space(8.0);
    switch(
        ui,
        &mut app.settings.updates.on,
        "Look for new versions",
        "Once a day, when Photogon starts, it asks GitHub for the number of the newest version. \
         Nothing about you or your pictures is sent. Help > Check for Updates always works.",
    );
    ui.add_space(8.0);
    if ui.button("Reset tool settings").clicked() {
        app.tools.options = Options::default();
    }
    ui.weak("Brush sizes, options bars and the like go back to how they were at first.");
    ui.add_space(8.0);
    if ui.button("Reset all shortcuts").clicked() {
        app.keymap = Default::default();
    }
    ui.add_space(8.0);
    if ui.button("Reset everything").clicked() {
        let recent = std::mem::take(&mut app.settings.recent);
        app.settings = Settings {
            recent,
            ..Settings::default()
        };
        app.keymap = Default::default();
        app.tools.options = Options::default();
        app.apply_history_limit();
        app.settings.look.apply(ctx);
    }
    ui.weak(
        "All preferences, saved workspaces, layer styles, tool presets and actions. Brushes, \
         gradients, patterns, swatches and shapes are kept.",
    );
}

pub fn interface(app: &mut PhotogonApp, ctx: &Context, ui: &mut Ui) {
    look::show(app, ctx, ui);
    ui.horizontal(|ui| {
        ui.label("Interface size");
        for (name, command) in [
            ("Smaller", Command::UiSmaller),
            ("Larger", Command::UiLarger),
        ] {
            let enabled = command.enabled(app);
            if ui.add_enabled(enabled, Button::new(name)).clicked() {
                app.run(ctx, command);
            }
        }
        ui.label(format!("{:.0}%", app.settings.ui_scale * 100.0));
        let reset = Command::UiReset.enabled(app);
        if ui.add_enabled(reset, Button::new("Reset size")).clicked() {
            app.run(ctx, Command::UiReset);
        }
    });
    ui.add_space(6.0);
    let spot = &mut app.settings.view.readout;
    choice(ui, "Show Transformation Values", spot, &ReadoutSpot::ALL);
    ui.weak("Sizes, distances and angles in a small box beside the pointer during a drag.");
    ui.add_space(6.0);
    switch(
        ui,
        &mut app.settings.look.task_bar,
        "Contextual Task Bar",
        "A bar below the picture with what is of use next. A right click beside the picture hides \
         and shows it, too.",
    );
    ui.add_space(6.0);
    switch(
        ui,
        &mut app.settings.view.gallery_names,
        "Show all Filter Gallery groups and names",
        "Lists the filters of the Filter Gallery in the Filter menu as well.",
    );
}

pub fn workspace(app: &mut PhotogonApp, ui: &mut Ui) {
    switch(
        ui,
        &mut app.settings.auto_collapse_icons,
        "Auto-Collapse Icon Panels",
        "A panel opened from its icon closes when you click somewhere else. Off: it stays open \
         until you click its icon again.",
    );
    ui.add_space(8.0);
    let current = app.settings.workspaces.current.clone();
    ui.label(format!("Workspace in use: {current}"));
    let changed = app.workspace_changed();
    let button = Button::new(format!("Reset {current}"));
    if ui.add_enabled(changed, button).clicked() {
        app.reset_workspace();
    }
    ui.weak("Puts the panels back where this workspace keeps them.");
}

pub fn history_log(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.label("Keep a text file of what was done:");
    let detail = &mut app.settings.history_log.detail;
    for (value, name) in [
        (Detail::Off, "Off"),
        (
            Detail::Sessions,
            "Sessions Only: pictures opened and closed",
        ),
        (
            Detail::Concise,
            "Concise: also every step in the History panel",
        ),
    ] {
        ui.radio_value(detail, value, name);
    }
    ui.add_space(8.0);
    let on = *detail != Detail::Off;
    let file = app.history_log_file();
    match &file {
        Some(file) => ui.label(format!("File: {}", file.display())),
        None => ui.weak("No settings folder is in use, so choose a file."),
    };
    ui.horizontal(|ui| {
        if ui.add_enabled(on, Button::new("Choose…")).clicked() {
            let kinds: &[(&str, &[&str])] = &[("Text", &["txt"])];
            if let Some(path) = app.picker.save(None, "history-log.txt", kinds) {
                app.settings.history_log.file = Some(path);
            }
        }
        let own = app.settings.history_log.file.is_some();
        if ui
            .add_enabled(own, Button::new("Use the settings folder"))
            .clicked()
        {
            app.settings.history_log.file = None;
        }
    });
    ui.weak("Times are written in UTC. Nothing is sent anywhere.");
}
