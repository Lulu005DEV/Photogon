//! Commands that Photoshop has a shortcut for and that were missing until the
//! second audit (0.3 Phase 22).

use egui::Context;
use photogon_core::filter::fx::FxKind;
use photogon_core::io::Parts;

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, ToFiles};
use crate::files::FileRequest;

/// The filter behind a command, for the two that have one of their own.
pub fn filter_of(command: Command) -> Option<FxKind> {
    match command {
        Command::AdaptiveWideAngle => Some(FxKind::AdaptiveWide),
        Command::LensCorrection => Some(FxKind::LensCorrection),
        _ => None,
    }
}

pub fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    if let Some(kind) = filter_of(command) {
        return super::fx::enabled(app, kind);
    }
    match command {
        C::FreeTransformCopy => {
            C::FreeTransform.enabled(app) && app.tab().is_some_and(|t| t.doc.active.is_some())
        }
        C::FillHistory => C::FillForeground.enabled(app),
        C::QuickExportLayer | C::ExportLayers => app
            .tab()
            .is_some_and(|t| !t.doc.parts(Parts::Picked(t.targets())).is_empty()),
        _ => true,
    }
}

impl PhotogonApp {
    pub(super) fn run_keyed(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        if let Some(kind) = filter_of(command) {
            return self.run_fx(ctx, kind);
        }
        match command {
            C::PreviousScreenMode => {
                let before = self.workspace.screen.mode.next().next();
                self.set_screen_mode(ctx, before);
            }
            C::FreeTransformCopy => self.transform_a_copy(ctx),
            C::FillHistory => crate::dialogs::fill_from_history(self),
            C::QuickExportLayer => {
                let tab = self.tab().map(|t| t.id);
                let asked = tab.map(|tab| FileRequest::QuickExportLayers { tab });
                self.requests.extend(asked);
            }
            C::ExportLayers => {
                self.dialog = ToFiles::for_picked(self).map(|d| Dialog::ToFiles(Box::new(d)));
            }
            _ => {}
        }
    }

    /// A copy of the layer, or of what is selected on it, with the transform
    /// box around it. Cancelling takes the copy away again.
    fn transform_a_copy(&mut self, ctx: &Context) {
        let steps = |app: &Self| app.tab().map(|t| t.history.applied());
        let before = steps(self);
        self.run(ctx, Command::LayerViaCopy);
        if steps(self) == before {
            return;
        }
        self.run(ctx, Command::FreeTransform);
        match &mut self.transform {
            Some(session) => session.placing = true,
            None => self.status = "There is nothing to transform.".into(),
        }
    }
}
