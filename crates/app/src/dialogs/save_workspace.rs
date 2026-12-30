//! Window > Workspace > New Workspace: keeps the panels as they are.

use egui::{Context, TextEdit};

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::workspace::presets::Workspaces;

pub struct SaveWorkspace {
    pub name: String,
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut SaveWorkspace) -> Outcome {
    let taken = Workspaces::is_built_in(d.name.trim());
    let empty = d.name.trim().is_empty();
    let choice = frame(ctx, "New Workspace", "Save", |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Name");
            ui.add(TextEdit::singleline(&mut d.name).desired_width(200.0))
                .labelled_by(label.id)
                .request_focus();
        });
        if taken {
            ui.colored_label(
                crate::theme::accent(),
                "That name belongs to a workspace that comes with Photogon.",
            );
        } else {
            let replaces = app
                .settings
                .workspaces
                .saved
                .iter()
                .any(|(n, _)| *n == d.name.trim());
            if replaces && !empty {
                ui.weak("A workspace with this name exists and will be replaced.");
            }
        }
    });
    match choice {
        Some(true) if !taken && !empty => {
            app.save_workspace(&d.name);
            Outcome::Close
        }
        Some(true) => Outcome::Keep,
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
