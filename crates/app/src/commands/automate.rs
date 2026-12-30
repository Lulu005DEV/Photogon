//! Batch, Image Processor, Run Script and Variables.

use egui::Context;

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{BatchDialog, BatchMode, Dialog, ScriptDialog, VariablesDialog};

pub fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    match command {
        // They open their own files, so no picture is needed.
        C::Batch | C::ImageProcessor => !app.jobs.is_busy(),
        // These change the open picture, and nothing else may be doing so.
        _ => app.tab().is_some() && !app.jobs.is_busy() && app.preview.is_none(),
    }
}

impl PhotogonApp {
    pub(super) fn run_automate_command(&mut self, _ctx: &Context, command: Command) {
        use Command as C;
        self.dialog = Some(match command {
            C::Batch => Dialog::Batch(Box::new(BatchDialog::new(BatchMode::Batch))),
            C::ImageProcessor => Dialog::Batch(Box::new(BatchDialog::new(BatchMode::Processor))),
            C::RunScript => Dialog::Script(Box::new(ScriptDialog::new(self))),
            C::DefineVariables => Dialog::Variables(Box::new(VariablesDialog::new(self))),
            _ => return,
        });
    }
}
