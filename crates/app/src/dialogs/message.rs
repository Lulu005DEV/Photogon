//! Information and unsaved-changes dialogs.

use egui::{Context, Id, Key, Modal, Modifiers, ScrollArea};

use super::{Outcome, last_line};
use crate::app::PhotogonApp;
use crate::files::FileRequest;

pub fn show(ctx: &Context, title: &str, lines: &[String]) -> Outcome {
    let mut outcome = Outcome::Keep;
    let modal = Modal::new(Id::unique("message")).show(ctx, |ui| {
        ui.set_width(440.0);
        ui.heading(title);
        ui.add_space(8.0);
        ScrollArea::vertical()
            .max_height(260.0)
            .min_scrolled_height(260.0)
            .show(ui, |ui| {
                for line in lines {
                    ui.label(format!("• {line}"));
                }
            });
        last_line(ui, |ui| {
            if ui.button("OK").clicked() {
                outcome = Outcome::Close;
            }
        });
    });
    // There is only one button, so Enter is for it.
    let enter = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    if enter || super::frame::given_up(&modal) {
        outcome = Outcome::Close;
    }
    outcome
}

pub fn confirm_close(app: &mut PhotogonApp, ctx: &Context, id: u64) -> Outcome {
    let Some(index) = app.tabs.iter().position(|t| t.id == id) else {
        return Outcome::Close;
    };
    let name = app.tabs[index].name.clone();
    let mut outcome = Outcome::Keep;
    let modal = Modal::new(Id::unique("confirm-close")).show(ctx, |ui| {
        ui.set_width(360.0);
        ui.heading("Save changes?");
        ui.label(format!("“{name}” has unsaved changes."));
        last_line(ui, |ui| {
            if ui.button("Cancel").clicked() {
                app.quitting = false;
                app.closing.clear();
                outcome = Outcome::Close;
            }
            if ui.button("Discard").clicked() {
                app.close_tab(index);
                outcome = Outcome::Close;
            }
            if ui.button("Save").clicked() {
                app.requests.push(FileRequest::Save {
                    tab: id,
                    choose: false,
                    close: true,
                });
                outcome = Outcome::Close;
            }
        });
    });
    if super::frame::given_up(&modal) {
        app.quitting = false;
        app.closing.clear();
        outcome = Outcome::Close;
    }
    outcome
}
