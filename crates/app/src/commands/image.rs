//! Free transform, rotations, flips, sizes and rasterising.

use egui::Context;
use photogon_ai::Model;
use photogon_core::transform::{Turn, turn_image, turn_layer};

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, SizeDialog, UpscaleDialog};
use crate::transforming;

fn turn_of(command: Command) -> Option<(Turn, bool)> {
    use Command as C;
    Some(match command {
        C::ImageClockwise => (Turn::Clockwise, true),
        C::ImageCounterClockwise => (Turn::CounterClockwise, true),
        C::ImageHalfTurn => (Turn::Half, true),
        C::ImageFlipHorizontal => (Turn::FlipHorizontal, true),
        C::ImageFlipVertical => (Turn::FlipVertical, true),
        C::LayerClockwise => (Turn::Clockwise, false),
        C::LayerCounterClockwise => (Turn::CounterClockwise, false),
        C::LayerHalfTurn => (Turn::Half, false),
        C::LayerFlipHorizontal => (Turn::FlipHorizontal, false),
        C::LayerFlipVertical => (Turn::FlipVertical, false),
        _ => return None,
    })
}

impl PhotogonApp {
    pub(super) fn run_image_command(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        match command {
            C::FreeTransform => transforming::begin(self),
            C::ImageSize | C::CanvasSize => {
                let dialog = SizeDialog::of(self, command == C::CanvasSize);
                self.dialog = dialog.map(|d| Dialog::Size(Box::new(d)));
            }
            C::Upscale => self.dialog = Some(Dialog::Upscale(UpscaleDialog::default())),
            C::SkyReplacement => {
                if !self.offer_model(Model::Object, Some(command)) {
                    self.dialog = Some(Dialog::Sky(Box::default()));
                }
            }
            C::Rasterize => {
                if let Some(tab) = self.tab_mut()
                    && let Some(id) = tab.doc.active
                {
                    tab.edit("Rasterize Layer", |doc| doc.rasterize(id));
                }
            }
            _ => {
                let Some((turn, whole)) = turn_of(command) else {
                    return;
                };
                let fonts = self.fonts.clone();
                let label = command.label();
                if whole {
                    self.record(photogon_core::automate::Step::Turn(turn));
                }
                self.edit_job(ctx, label, move |doc| {
                    let fonts = &mut fonts.library();
                    if whole {
                        turn_image(doc, turn, fonts);
                        true
                    } else {
                        doc.active
                            .is_some_and(|id| turn_layer(doc, id, turn, fonts))
                    }
                });
                if whole && let Some(tab) = self.tab_mut() {
                    tab.view.fit_pending = true;
                }
            }
        }
    }
}
