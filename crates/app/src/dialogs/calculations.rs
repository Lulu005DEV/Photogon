//! Calculations: combine two sources into a channel, a selection or a document.

use crate::widgets::Slider;
use egui::{Context, Ui};
use photogon_core::blend::BlendMode;
use photogon_core::calc::{Calculation, Source, calculate};
use photogon_core::doc::{ChannelKind, Document};
use photogon_core::select::SelectOp;

use super::operand::{Picker, blend_combo};
use super::{Outcome, frame};
use crate::app::PhotogonApp;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Result {
    Channel,
    Selection,
    Document,
}

pub struct CalcDialog {
    a: Picker,
    b: Picker,
    blend: BlendMode,
    opacity: u8,
    result: Result,
}

impl CalcDialog {
    pub fn new(doc: &Document) -> Self {
        let second = doc
            .channels()
            .first()
            .map_or(Source::Merged, |c| Source::Channel(c.id));
        Self {
            a: Picker::new(doc, Source::Merged),
            b: Picker::new(doc, second),
            blend: BlendMode::Multiply,
            opacity: 100,
            result: Result::Channel,
        }
    }

    fn body(&mut self, ui: &mut Ui) {
        ui.label("Source 1");
        self.a.ui(ui, "calc-a");
        ui.label("Source 2");
        self.b.ui(ui, "calc-b");
        ui.horizontal(|ui| {
            ui.label("Blending");
            blend_combo(ui, "calc-blend", &mut self.blend);
        });
        ui.add(
            Slider::new(&mut self.opacity, 0..=100)
                .suffix("%")
                .text("Opacity"),
        );
        ui.horizontal(|ui| {
            ui.label("Result");
            ui.selectable_value(&mut self.result, Result::Channel, "New channel");
            ui.selectable_value(&mut self.result, Result::Selection, "Selection");
            ui.selectable_value(&mut self.result, Result::Document, "New document");
        });
    }

    fn calculation(&self) -> Calculation {
        Calculation {
            a: self.a.operand,
            b: self.b.operand,
            blend: self.blend,
            opacity: f32::from(self.opacity) / 100.0,
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut CalcDialog) -> Outcome {
    match frame(ctx, "Calculations", "OK", |ui| dialog.body(ui)) {
        Some(true) => {
            run(app, dialog);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn run(app: &mut PhotogonApp, dialog: &CalcDialog) {
    let calc = dialog.calculation();
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let Some(plane) = calculate(&tab.doc, &calc) else {
        app.status = "Calculations: a source no longer exists.".into();
        return;
    };
    match dialog.result {
        Result::Channel => {
            let id = tab.edit("Calculations", |doc| {
                doc.add_channel(None, ChannelKind::Alpha, plane)
            });
            tab.channel = Some(id);
        }
        Result::Selection => {
            tab.edit("Calculations", |doc| {
                let id = doc.add_channel(None, ChannelKind::Alpha, plane);
                doc.load_selection(id, SelectOp::Replace, false);
                doc.remove_channel(id);
            });
        }
        Result::Document => {
            let mut doc = Document::new(tab.doc.width, tab.doc.height, Some([255; 4]));
            let id = doc.add_channel(Some("Calculation".into()), ChannelKind::Alpha, plane);
            if let Some(c) = doc.channel_mut(id) {
                c.visible = true;
            }
            app.new_untitled(doc);
        }
    }
}
