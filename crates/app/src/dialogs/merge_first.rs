//! Image > Mode with several layers: whether to merge them first. Layers mix
//! differently in another mode or depth, so the picture can change its look.

use egui::{Context, Id, Key, Modal, Modifiers};
use photogon_core::doc::Document;

use super::{Outcome, last_line};
use crate::app::PhotogonApp;
use crate::commands::Command;

/// The question, and the command it is about.
pub struct MergeFirst(pub Command);

/// Makes one layer of what is seen: the Background if there is one, and
/// otherwise a layer that keeps what is see-through.
pub fn merge_all(doc: &mut Document) {
    if doc.background().is_some() {
        doc.flatten_image();
        return;
    }
    let Some(merged) = doc.merge_visible() else {
        return;
    };
    let hidden: Vec<_> = doc
        .root()
        .iter()
        .copied()
        .filter(|&id| id != merged)
        .collect();
    for id in hidden {
        doc.remove(id);
    }
    doc.active = Some(merged);
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &MergeFirst) -> Outcome {
    let mut answer = None;
    let depth = crate::commands::depth_of(dialog.0).is_some();
    let what = if depth { "bit depth" } else { "color mode" };
    let modal = Modal::new(Id::unique("merge-first")).show(ctx, |ui| {
        ui.set_width(400.0);
        ui.heading("Merge layers first?");
        ui.label(format!(
            "Layers can mix differently in another {what}, so the picture may look different. \
             Merged into one layer first, it keeps its look."
        ));
        last_line(ui, |ui| {
            if ui.button("Cancel").clicked() {
                answer = Some(None);
            }
            if ui.button("Don't Merge").clicked() {
                answer = Some(Some(false));
            }
            if ui.button("Merge").clicked() {
                answer = Some(Some(true));
            }
        });
    });
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
        answer = Some(Some(false));
    }
    if super::frame::given_up(&modal) {
        answer = Some(None);
    }
    match answer {
        Some(Some(merge)) => {
            app.dialog = None;
            app.change_mode(ctx, dialog.0, merge);
            Outcome::Close
        }
        Some(None) => Outcome::Close,
        None => Outcome::Keep,
    }
}
