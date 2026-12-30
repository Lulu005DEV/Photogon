//! Edit > Fade… (Ctrl+Shift+F), as in Photoshop: right after a filter, a
//! stroke or a fill, how much of it to keep and how it blends with what was
//! there before. The canvas shows the result while the dialog is open.

use egui::Context;
use photogon_core::blend::BlendMode;
use photogon_core::select::fill_with::fade;
use photogon_core::{IRect, Layer, LayerId};

use super::fill::blending;
use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::session::Tab;

pub struct FadeDialog {
    pub percent: f32,
    pub mode: BlendMode,
    id: LayerId,
    label: String,
    before: Layer,
    after: Layer,
    rect: IRect,
    /// What the canvas shows at the moment.
    shown: (f32, BlendMode),
}

impl FadeDialog {
    /// Right after a step that changed one layer's pixels, and not after a
    /// Fade or an undo.
    pub fn possible(tab: &Tab) -> bool {
        let faded = tab
            .history
            .last_label()
            .is_some_and(|l| l.starts_with("Fade"));
        !faded && !tab.history.can_redo() && tab.history.last_pixel_layer().is_some()
    }

    /// Looks one step back in the history for the layer before the last
    /// step. `None` unless that step changed only one layer's pixels.
    pub fn for_tab(tab: &mut Tab) -> Option<Self> {
        tab.finish_gesture();
        if !Self::possible(tab) {
            return None;
        }
        let id = tab.history.last_pixel_layer()?;
        let label = tab.history.last_label()?.to_owned();
        let after = tab.doc.layer(id)?.clone();
        tab.history.undo(&mut tab.doc);
        let before = tab.doc.layer(id).cloned();
        tab.history.redo(&mut tab.doc);
        let before = before?;
        Some(Self {
            percent: 100.0,
            mode: BlendMode::Normal,
            id,
            label,
            rect: before.pixel_bounds().union(after.pixel_bounds()),
            before,
            after,
            shown: (100.0, BlendMode::Normal),
        })
    }

    /// Puts `percent` and `mode` on the canvas, if they changed.
    fn preview(&mut self, tab: &mut Tab) {
        if (self.percent, self.mode) == self.shown {
            return;
        }
        self.put_back(tab);
        fade(
            &mut tab.doc,
            self.id,
            (&self.before, &self.after),
            self.rect,
            (self.percent / 100.0, self.mode),
        );
        self.shown = (self.percent, self.mode);
    }

    /// Back to the step as it was.
    fn put_back(&self, tab: &mut Tab) {
        if let Some(layer) = tab.doc.layer_mut(self.id) {
            layer.pixels = self.after.pixels.clone();
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut FadeDialog) -> Outcome {
    let title = format!("Fade {}", d.label);
    let choice = frame(ctx, &title, "OK", |ui| {
        blending(ui, "fade-mode", &mut d.mode, &mut d.percent);
    });
    let Some(tab) = app.tab_mut() else {
        return Outcome::Close;
    };
    d.preview(tab);
    match choice {
        Some(true) => {
            // The step as it was, then the faded result: one more step.
            let mut unfaded = tab.doc.clone();
            if let Some(layer) = unfaded.layer_mut(d.id) {
                layer.pixels = d.after.pixels.clone();
            }
            tab.history.commit(&title, &unfaded, &tab.doc);
            Outcome::Close
        }
        Some(false) => {
            d.put_back(tab);
            Outcome::Close
        }
        None => Outcome::Keep,
    }
}

impl PhotogonApp {
    /// Fade, and Toggle Last State (Ctrl+Alt+Z): undo the last step, or redo
    /// it if it was just undone.
    pub fn run_fade(&mut self, command: crate::commands::Command) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        if command == crate::commands::Command::ToggleLastState {
            if tab.history.can_redo() {
                tab.redo();
            } else {
                tab.undo();
            }
            return;
        }
        match FadeDialog::for_tab(tab) {
            Some(dialog) => self.dialog = Some(super::Dialog::Fade(Box::new(dialog))),
            None => self.status = "Fade works right after a filter, a stroke or a fill.".into(),
        }
    }
}
