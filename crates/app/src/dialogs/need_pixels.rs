//! What a pixel edit asks on a layer that is not made of pixels.

use egui::Context;
use photogon_core::LayerKind;

use super::{Outcome, last_line, modal};
use crate::app::PhotogonApp;
use crate::commands::pixels_first::{self, NeedPixels, Then};

/// What the thing asked for is called in a sentence.
fn asked(then: Then) -> String {
    match then {
        Then::Command(c) => c.label().trim_end_matches('…').to_owned(),
        Then::Fx(k) => k.label().trim_end_matches('…').to_owned(),
        Then::Tool(t) => format!("The {} tool", t.label()),
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, need: NeedPixels) -> Outcome {
    let layer = app.tab().and_then(|t| t.doc.layer(need.layer));
    let Some(layer) = layer else {
        return Outcome::Close;
    };
    let (kind, lost) = match layer.props.kind {
        LayerKind::Text(_) => ("a text layer", "its text can no longer be edited"),
        LayerKind::Shape(_) => ("a shape layer", "its outline can no longer be edited"),
        LayerKind::Fill(_) => ("a fill layer", "its fill can no longer be edited"),
        _ => ("a smart object", "its original is no longer kept"),
    };
    let first = format!(
        "{} changes pixels, and “{}” is {kind}.",
        asked(need.then),
        layer.props.name
    );
    let second = if need.smart {
        format!(
            "Rasterize it, or convert it to a smart object so that the filter stays editable. \
             Either way {lost}."
        )
    } else {
        format!("It has to be rasterized first. After that {lost}.")
    };
    let mut pick = None;
    let away = modal(ctx, 400.0, |ui| {
        ui.heading("This layer has no pixels yet");
        ui.add_space(8.0);
        ui.label(first);
        ui.label(second);
        last_line(ui, |ui| {
            if ui.button("Cancel").clicked() {
                pick = Some(None);
            }
            if need.smart && ui.button("Convert to Smart Object").clicked() {
                pick = Some(Some(true));
            }
            if ui.button("Rasterize").clicked() {
                pick = Some(Some(false));
            }
        });
    });
    match pick {
        Some(Some(smart)) => {
            pixels_first::go_on(app, ctx, need, smart);
            Outcome::Close
        }
        Some(None) => Outcome::Close,
        None if away => Outcome::Close,
        None => Outcome::Keep,
    }
}
