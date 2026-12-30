//! Window > Customize Menus: choose which commands the menus list.

use egui::{Context, ScrollArea, TextEdit};

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::settings::MenuPrefs;
use crate::settings::menus::PROTECTED;

pub struct CustomizeMenus {
    pub query: String,
    /// The choices when the dialog opened, for Cancel.
    before: MenuPrefs,
}

impl CustomizeMenus {
    pub fn new(app: &PhotogonApp) -> Self {
        Self {
            query: String::new(),
            before: app.settings.menus.clone(),
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut CustomizeMenus) -> Outcome {
    let choice = frame(ctx, "Customize Menus", "Done", |ui| {
        ui.weak("Commands you hide leave the menus. They still work from their keys and from Search Commands.");
        ui.horizontal(|ui| {
            let label = ui.label("Filter");
            ui.add(TextEdit::singleline(&mut d.query).desired_width(220.0))
                .labelled_by(label.id);
            if ui.button("Show all").clicked() {
                app.settings.menus = MenuPrefs::default();
            }
        });
        let words: Vec<String> = d.query.split_whitespace().map(str::to_lowercase).collect();
        ScrollArea::vertical()
            .max_height(320.0)
            .min_scrolled_height(320.0)
            .show(ui, |ui| {
                for &command in Command::ALL {
                    let label = command.label();
                    if PROTECTED.contains(&command)
                        || !words.iter().all(|w| label.to_lowercase().contains(w))
                    {
                        continue;
                    }
                    let mut shown = !app.settings.menus.is_hidden(command);
                    if ui.checkbox(&mut shown, label).changed() {
                        app.settings.menus.set_hidden(command, !shown);
                    }
                }
            });
    });
    match choice {
        Some(true) => Outcome::Close,
        Some(false) => {
            app.settings.menus = d.before.clone();
            Outcome::Close
        }
        None => Outcome::Keep,
    }
}
