//! Apply Image: blend a source into the active layer.

use crate::widgets::Slider;
use egui::{Context, Ui};
use photogon_core::blend::BlendMode;
use photogon_core::calc::{ApplyImage, Source, Target, apply_image};
use photogon_core::doc::Document;

use super::operand::{Picker, blend_combo};
use super::{Outcome, frame};
use crate::app::PhotogonApp;

pub struct ApplyDialog {
    source: Picker,
    blend: BlendMode,
    opacity: u8,
    target: Target,
    channels: &'static [&'static str],
}

impl ApplyDialog {
    pub fn new(doc: &Document) -> Self {
        Self {
            source: Picker::new(doc, Source::Merged),
            blend: BlendMode::Normal,
            opacity: 100,
            target: Target::Whole,
            channels: doc.info.mode.channel_names(),
        }
    }

    fn body(&mut self, ui: &mut Ui) {
        ui.label("Source");
        self.source.ui(ui, "apply");
        ui.horizontal(|ui| {
            ui.label("Blending");
            blend_combo(ui, "apply-blend", &mut self.blend);
        });
        ui.add(
            Slider::new(&mut self.opacity, 0..=100)
                .suffix("%")
                .text("Opacity"),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("Change");
            for (i, name) in self.channels.iter().enumerate() {
                let part = i.checked_sub(1).map(|i| Target::One(i as u8));
                ui.selectable_value(&mut self.target, part.unwrap_or(Target::Whole), *name);
            }
        });
        ui.weak("Changes the active pixel layer, inside the selection.");
    }

    fn params(&self) -> ApplyImage {
        ApplyImage {
            source: self.source.operand,
            blend: self.blend,
            opacity: f32::from(self.opacity) / 100.0,
            target: self.target,
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut ApplyDialog) -> Outcome {
    match frame(ctx, "Apply Image", "OK", |ui| dialog.body(ui)) {
        Some(true) => {
            let params = dialog.params();
            app.edit_job_notes(ctx, "Apply Image", move |doc| {
                apply_image(doc, &params).then(Vec::new)
            });
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
