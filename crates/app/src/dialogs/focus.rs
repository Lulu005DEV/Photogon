//! Focus Area: selects the parts of the picture that are in focus, judged by
//! how much fine detail each place has.

use crate::widgets::Slider;
use egui::Context;
use photogon_core::segment::{Image, focus_area};
use photogon_core::select::{self, Coverage, SelectOp};

use super::preview::Preview;
use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::session::Tab;

pub struct FocusDialog {
    preview: Preview,
    /// 0 to 10: how far from perfectly sharp still counts as in focus.
    range: f32,
    /// 0 to 10: how much of the fine detail is noise to ignore.
    noise: f32,
    mask: Vec<u8>,
    stale: bool,
}

impl FocusDialog {
    pub fn new(tab: &Tab) -> Self {
        let preview = Preview::new(&tab.doc, &tab.colors());
        let n = preview.image.w * preview.image.h;
        Self {
            preview,
            range: 4.0,
            noise: 3.0,
            mask: vec![0; n],
            stale: true,
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut FocusDialog) -> Outcome {
    let choice = frame(ctx, "Focus Area (basic)", "OK", |ui| {
        let label = ui.label("In-focus range");
        dialog.stale |= ui
            .add(Slider::new(&mut dialog.range, 0.0..=10.0))
            .labelled_by(label.id)
            .changed();
        let label = ui.label("Image noise level");
        dialog.stale |= ui
            .add(Slider::new(&mut dialog.noise, 0.0..=10.0))
            .labelled_by(label.id)
            .changed();
        let before = dialog.preview.mode;
        dialog.preview.mode_combo(ui);
        dialog.stale |= before != dialog.preview.mode;
        if dialog.stale {
            dialog.mask = focus_area(&dialog.preview.image, dialog.range, dialog.noise);
            dialog.preview.changed();
            dialog.stale = false;
        }
        let mask = dialog.mask.clone();
        dialog.preview.show(ui, &mask);
        ui.weak(
            "Basic: it goes by how crisp the edges are. The preview is a reduced copy, so the result \
             at full size can differ a little.",
        );
    });
    match choice {
        Some(true) => {
            let (range, noise) = (dialog.range, dialog.noise);
            app.edit_job_missing(ctx, "Focus Area", "nothing is in focus.", move |doc| {
                let canvas = doc.canvas();
                let image = Image::from_doc(doc, canvas);
                let data = focus_area(&image, range, noise);
                if data.iter().all(|&v| v == 0) {
                    return None;
                }
                select::apply(doc, Coverage { rect: canvas, data }, SelectOp::Replace, 0.0);
                Some(Vec::new())
            });
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
