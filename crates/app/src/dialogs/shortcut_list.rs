//! Keyboard Shortcuts: every tool key and command shortcut at a glance, and
//! the way to the page of Preferences where they are changed.

use egui::{Context, Grid, Id, Modal, ScrollArea, TextEdit};

use super::Outcome;
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::settings::shortcut_text;
use crate::tools::Tool;

#[derive(Default)]
pub struct ShortcutList {
    pub query: String,
}

fn wanted(query: &str, label: &str) -> bool {
    let label = label.to_lowercase();
    query
        .split_whitespace()
        .all(|w| label.contains(&w.to_lowercase()))
}

/// Tool names with their keys, for the ones that match.
pub fn tool_rows(query: &str) -> Vec<(&'static str, String)> {
    Tool::ALL
        .iter()
        .filter(|t| wanted(query, t.label()))
        .map(|&t| {
            (
                t.label(),
                t.key().map(|k| k.name().to_owned()).unwrap_or_default(),
            )
        })
        .collect()
}

/// Commands that have a shortcut, as text, for the ones that match.
pub fn command_rows(app: &PhotogonApp, ctx: &Context, query: &str) -> Vec<(&'static str, String)> {
    Command::ALL
        .iter()
        .filter(|c| wanted(query, c.label()))
        .filter_map(|&c| {
            let keys = app.keymap.shortcuts(c);
            (!keys.is_empty()).then(|| {
                let text: Vec<String> = keys.iter().map(|s| shortcut_text(ctx, s)).collect();
                (c.label(), text.join(", "))
            })
        })
        .collect()
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut ShortcutList) -> Outcome {
    let tools = tool_rows(&d.query);
    let commands = command_rows(app, ctx, &d.query);
    let mut change = false;
    let modal = Modal::new(Id::unique("shortcut-list")).show(ctx, |ui| {
        ui.set_width(480.0);
        ui.heading("Keyboard Shortcuts");
        ui.horizontal(|ui| {
            let label = ui.label("Filter");
            ui.add(TextEdit::singleline(&mut d.query).desired_width(300.0))
                .labelled_by(label.id);
        });
        ScrollArea::vertical()
            .max_height(380.0)
            .min_scrolled_height(380.0)
            .show(ui, |ui| {
                for (title, rows) in [("Tools", &tools), ("Commands", &commands)] {
                    if rows.is_empty() {
                        continue;
                    }
                    ui.add_space(6.0);
                    ui.strong(title);
                    Grid::new(title)
                        .num_columns(2)
                        .striped(true)
                        .show(ui, |ui| {
                            for (name, keys) in rows {
                                ui.label(*name);
                                ui.monospace(keys);
                                ui.end_row();
                            }
                        });
                }
            });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            change = ui.button("Change Shortcuts…").clicked();
            ui.button("Close").clicked()
        })
        .inner
    });
    if change {
        app.open_preferences(super::PrefsPage::Shortcuts);
        return Outcome::Close;
    }
    if modal.inner || super::frame::given_up(&modal) {
        Outcome::Close
    } else {
        Outcome::Keep
    }
}
