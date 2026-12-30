//! Transform modes, rotating the canvas by any angle, Trim, Reveal All,
//! Content-Aware Scale and resetting the view's rotation.

use egui::Context;
use photogon_core::doc::LayerKind;
use photogon_core::transform::reveal_all;

use super::Command;
use super::enabled::movable;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, DuplicateImage, RotateDialog, TrimDialog};
use crate::transforming::{self, Mode, Only};

/// The active layer is an unlocked raster layer that has pixels.
fn scalable(app: &PhotogonApp) -> bool {
    app.tab().is_some_and(|t| {
        t.doc.active_layer().is_some_and(|l| {
            matches!(l.props.kind, LayerKind::Raster)
                && !l.props.locks.pixels
                && (!l.locks().position || l.is_background() && t.doc.selection.is_some())
                && !l.pixel_bounds().is_empty()
        })
    })
}

pub fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let idle = !app.jobs.is_busy();
    match command {
        C::ImageDuplicate => app.tab().is_some(),
        C::RotateCanvasAny | C::TrimImage | C::RevealAll => idle && app.tab().is_some(),
        C::ContentAwareScale => idle && scalable(app),
        C::TransformSelectionHandles => {
            idle && app.tab().is_some_and(|t| t.doc.selection.is_some())
        }
        C::ViewResetRotation => app.tab().is_some_and(|t| t.view.angle != 0.0),
        C::PuppetWarp | C::PerspectiveWarp => idle && movable(app),
        _ => idle && (movable(app) || transforming::path::ready(app)),
    }
}

fn mode_of(command: Command) -> Option<Mode> {
    use Command as C;
    Some(match command {
        C::TransformSkew => Mode::Skew,
        C::TransformDistort => Mode::Distort,
        C::TransformPerspective => Mode::Perspective,
        C::TransformWarp => Mode::Warp,
        C::PuppetWarp => Mode::Puppet,
        C::PerspectiveWarp => Mode::PerspectiveWarp,
        _ => return None,
    })
}

impl PhotogonApp {
    pub(super) fn run_transform_command(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        if let Some(only) = match command {
            C::TransformScale => Some(Only::Scale),
            C::TransformRotate => Some(Only::Rotate),
            _ => None,
        } {
            transforming::begin_with(self, Mode::Free, false);
            if let Some(s) = &mut self.transform {
                s.only = only;
            }
            return;
        }
        if let Some(mode) = mode_of(command) {
            return transforming::begin_with(self, mode, false);
        }
        match command {
            C::TransformSelectionHandles => transforming::begin_with(self, Mode::Free, true),
            C::RotateCanvasAny => self.dialog = Some(Dialog::Rotate(RotateDialog::default())),
            C::ImageDuplicate => {
                self.dialog = DuplicateImage::new(self).map(Dialog::DuplicateImage);
            }
            C::TrimImage => self.dialog = Some(Dialog::Trim(TrimDialog::default())),
            C::RevealAll => {
                self.edit_job(ctx, "Reveal All", reveal_all);
                if let Some(tab) = self.tab_mut() {
                    tab.view.fit_pending = true;
                }
            }
            C::ContentAwareScale => transforming::carve::begin(self),
            C::ViewResetRotation => {
                if let Some(tab) = self.tab_mut() {
                    tab.view.reset_rotation();
                }
            }
            _ => {}
        }
    }
}
