//! Window > Edit Toolbar: which tools show, in what order, and how many columns.

use egui::{Context, ScrollArea, Ui};

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::settings::ToolbarPrefs;
use crate::tools::groups;

pub struct EditToolbar {
    /// What the strip was like when the dialog opened, for Cancel.
    before: ToolbarPrefs,
}

impl EditToolbar {
    pub fn new(app: &PhotogonApp) -> Self {
        Self {
            before: app.settings.toolbar.clone(),
        }
    }
}

fn list(app: &mut PhotogonApp, ui: &mut Ui) {
    let prefs = &mut app.settings.toolbar;
    let all = {
        // The arrangement as it is, with hidden tools shown in place.
        let mut shown = ToolbarPrefs::default();
        shown.order.clone_from(&prefs.order);
        groups::arranged(&shown).0
    };
    for group in &all {
        ui.horizontal(|ui| {
            let name = group.name;
            for (text, up) in [("Up", true), ("Down", false)] {
                let r = ui.small_button(text);
                let word = text.to_lowercase();
                r.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        format!("Move group {name} {word}"),
                    )
                });
                if r.clicked() {
                    groups::move_group(prefs, group.name, up);
                }
            }
            ui.weak(format!("Group {name}"));
        });
        for &tool in &group.tools {
            let mut shown = !prefs.is_hidden(tool.label());
            if ui.checkbox(&mut shown, tool.label()).changed() {
                groups::set_shown(prefs, tool, shown);
            }
        }
        ui.separator();
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut EditToolbar) -> Outcome {
    let choice = frame(ctx, "Edit Toolbar", "Done", |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(&mut app.settings.toolbar.one_column, "One column");
            if ui.button("Reset Toolbar").clicked() {
                app.settings.toolbar = ToolbarPrefs::default();
            }
        });
        ui.weak("Tools you hide stay under the Extra Tools button.");
        ScrollArea::vertical()
            .max_height(360.0)
            .min_scrolled_height(360.0)
            .show(ui, |ui| list(app, ui));
    });
    match choice {
        Some(true) => Outcome::Close,
        Some(false) => {
            app.settings.toolbar = d.before.clone();
            Outcome::Close
        }
        None => Outcome::Keep,
    }
}
