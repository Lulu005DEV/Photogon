//! What the bin in the Layers panel asks before it deletes.

use egui::Context;

use super::{Outcome, frame};
use crate::app::PhotogonApp;

pub fn show(app: &mut PhotogonApp, ctx: &Context, ask_again: &mut bool) -> Outcome {
    let Some(tab) = app.tab() else {
        return Outcome::Close;
    };
    let picked = tab.targets();
    let text = match picked.as_slice() {
        [] => return Outcome::Close,
        [one] => {
            let layer = tab.doc.layer(*one);
            let name = layer.map_or("", |l| &l.props.name);
            format!("Delete the layer “{name}”?")
        }
        many => format!("Delete the {} selected layers?", many.len()),
    };
    let choice = frame(ctx, "Delete Layer", "Yes", |ui| {
        ui.label(text);
        ui.add_space(4.0);
        let mut quiet = !*ask_again;
        ui.checkbox(&mut quiet, "Don't show again");
        *ask_again = !quiet;
    });
    match choice {
        Some(true) => {
            app.settings.panels.ask_before_bin = *ask_again;
            app.delete_layers(false);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
