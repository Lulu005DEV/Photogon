//! A one-number dialog for feathering and resizing the selection.

use egui::{Context, DragValue};
use photogon_core::select;

use super::{Outcome, frame};
use crate::app::PhotogonApp;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AmountKind {
    Feather,
    Expand,
    Contract,
    Smooth,
    Border,
}

pub struct AmountDialog {
    pub kind: AmountKind,
    pub pixels: u32,
    /// Feather: an edge along the side of the canvas softens too.
    pub at_bounds: bool,
}

impl AmountDialog {
    pub fn new(kind: AmountKind) -> Self {
        Self {
            kind,
            pixels: 5,
            at_bounds: false,
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut AmountDialog) -> Outcome {
    let title = match dialog.kind {
        AmountKind::Feather => "Feather Selection",
        AmountKind::Expand => "Expand Selection",
        AmountKind::Contract => "Contract Selection",
        AmountKind::Smooth => "Smooth Selection",
        AmountKind::Border => "Border Selection",
    };
    let choice = frame(ctx, title, "OK", |ui| {
        ui.horizontal(|ui| {
            let label = ui.label(if dialog.kind == AmountKind::Border {
                "Width"
            } else {
                "Radius"
            });
            let drag = DragValue::new(&mut dialog.pixels)
                .range(1..=500)
                .suffix(" px");
            let field = ui.add(drag).labelled_by(label.id);
            crate::widgets::offer_first(ui, &field);
        });
        if dialog.kind == AmountKind::Feather {
            ui.checkbox(&mut dialog.at_bounds, "Apply effect at canvas bounds")
                .on_hover_text(
                    "Off: where the selection reaches the side of the picture, that side stays \
                     fully selected.",
                );
        }
    });
    match choice {
        Some(true) => {
            let (kind, pixels, at_bounds) = (dialog.kind, dialog.pixels, dialog.at_bounds);
            // History says what was done, without the word "Selection".
            let step = title.split(' ').next().unwrap_or(title);
            app.edit_job(ctx, step, move |doc| match kind {
                AmountKind::Feather => select::feather(doc, pixels as f32, at_bounds),
                AmountKind::Expand => select::grow(doc, pixels),
                AmountKind::Contract => select::shrink(doc, pixels),
                AmountKind::Smooth => select::smooth(doc, pixels),
                AmountKind::Border => select::border(doc, pixels),
            });
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
