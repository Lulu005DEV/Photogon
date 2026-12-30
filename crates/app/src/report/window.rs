//! The window that shows the report before it is saved.

use egui::{Context, ScrollArea, TextEdit, TextStyle};

use super::gather;
use crate::app::PhotogonApp;
use crate::dialogs::{Outcome, last_line, modal};

/// The report as it is shown. The person can write in it and take things out.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportDialog {
    pub text: String,
}

impl ReportDialog {
    pub fn new(app: &PhotogonApp, ctx: &Context) -> Self {
        Self {
            text: gather(app, ctx),
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut ReportDialog) -> Outcome {
    let (mut close, mut save) = (false, false);
    let closed = modal(ctx, 640.0, |ui| {
        ui.heading("Test Report");
        ui.label("Everything in the report is below. You can write in it, or take something out.");
        ui.add_space(4.0);
        ScrollArea::vertical()
            .max_height(360.0)
            .min_scrolled_height(360.0)
            .show(ui, |ui| {
                let edit = TextEdit::multiline(&mut d.text).font(TextStyle::Monospace);
                let edit = ui.add(edit.desired_width(f32::INFINITY));
                edit.widget_info(|| {
                    let kind = egui::Role::MultilineTextInput;
                    egui::WidgetInfo::labeled(kind, true, "Report")
                });
            });
        last_line(ui, |ui| {
            save = ui.button("Save…").clicked();
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(d.text.clone());
                app.status = "The report is on the clipboard.".to_owned();
            }
            close = ui.button("Close").clicked();
        });
    });
    if save {
        let name = "Photogon test report.txt";
        if let Some(path) = app.picker.save(None, name, &[("Text", &["txt"])]) {
            app.status = match std::fs::write(&path, &d.text) {
                Ok(()) => "The test report is saved.".to_owned(),
                Err(e) => format!("Could not save the test report: {e}."),
            };
            close = true;
        }
    }
    if close || closed {
        Outcome::Close
    } else {
        Outcome::Keep
    }
}
