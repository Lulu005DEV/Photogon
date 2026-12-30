//! Upscale (basic): two, three or four times larger, with the edges sharpened.

use crate::widgets::Slider;
use egui::Context;
use photogon_core::transform::upscale;

use super::{Outcome, frame};
use crate::app::PhotogonApp;

pub struct UpscaleDialog {
    pub factor: u32,
    /// Percent; zero leaves the edges as the resampling left them.
    pub sharpen: u32,
}

impl Default for UpscaleDialog {
    fn default() -> Self {
        Self {
            factor: 2,
            sharpen: 100,
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut UpscaleDialog) -> Outcome {
    let size = app.tab().map(|t| (t.doc.width, t.doc.height));
    let choice = frame(ctx, "Upscale (basic)", "OK", |ui| {
        ui.horizontal(|ui| {
            for n in [2, 3, 4] {
                ui.selectable_value(&mut d.factor, n, format!("{n}×"));
            }
        });
        ui.add(Slider::new(&mut d.sharpen, 0..=300).text("Sharpen edges %"));
        if let Some((w, h)) = size {
            ui.label(format!("{} × {} px", w * d.factor, h * d.factor));
        }
        ui.weak("The usual resampling, then an unsharp mask. No detail is invented.");
    });
    match choice {
        Some(true) => {
            let (factor, sharpen) = (d.factor, d.sharpen as f32 / 100.0);
            let fonts = app.fonts.clone();
            app.edit_job(ctx, "Upscale", move |doc| {
                upscale(doc, factor, sharpen, &mut fonts.library())
            });
            if let Some(tab) = app.tab_mut() {
                tab.view.fit_pending = true;
            }
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
