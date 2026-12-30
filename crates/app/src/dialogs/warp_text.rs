//! Type > Warp Text: bends a whole text layer, shown on the picture while
//! the dialog is open.

use std::sync::Arc;

use crate::widgets::{Keyboard, Slider};
use egui::{Align2, ComboBox, Context, Ui, Window};
use photogon_core::doc::{LayerKind, TextWarp, WarpStyle};
use photogon_core::{Document, LayerId};

use super::{Dialog, Outcome, beside};
use crate::app::PhotogonApp;
use crate::fonts::Fonts;
use crate::tools::spec_of;

pub struct WarpDialog {
    id: LayerId,
    warp: Option<TextWarp>,
}

impl PhotogonApp {
    /// Opens Warp Text on the active text layer.
    pub fn open_warp_text(&mut self) {
        crate::tools::finish_text(self);
        let Some(id) = self.tab().and_then(|t| t.doc.active) else {
            return;
        };
        let Some(spec) = spec_of(self, id) else {
            return;
        };
        if self.begin_preview() {
            let warp = spec.warp;
            self.dialog = Some(Dialog::Warp(Box::new(WarpDialog { id, warp })));
        }
    }
}

fn apply(id: LayerId, warp: Option<TextWarp>, fonts: Fonts) -> impl Fn(&mut Document) {
    move |doc| {
        if let Some(layer) = doc.layer_mut(id)
            && let LayerKind::Text(spec) = &mut layer.props.kind
        {
            spec.warp = warp;
            let plane = fonts.library().render(spec);
            doc.set_drawn(id, plane);
        }
    }
}

fn percent(ui: &mut Ui, name: &str, value: &mut f32) {
    let mut shown = *value * 100.0;
    ui.horizontal(|ui| {
        let label = ui.label(name);
        let slider = Slider::new(&mut shown, -100.0..=100.0)
            .suffix("%")
            .fixed_decimals(0);
        ui.add(slider).labelled_by(label.id);
    });
    *value = shown / 100.0;
}

fn controls(ui: &mut Ui, warp: &mut Option<TextWarp>) {
    ui.horizontal(|ui| {
        let label = ui.label("Style");
        ComboBox::from_id_salt("warp-style")
            .selected_text(warp.map_or("None", |w| w.style.label()))
            .height(420.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(warp.is_none(), "None").clicked() {
                    *warp = None;
                }
                ui.separator();
                for style in WarpStyle::ALL {
                    let on = warp.is_some_and(|w| w.style == style);
                    if ui.selectable_label(on, style.label()).clicked() && !on {
                        // Changing the style keeps the numbers.
                        *warp = Some(match *warp {
                            Some(w) => TextWarp { style, ..w },
                            None => TextWarp::new(style),
                        });
                    }
                }
            })
            .response
            .labelled_by(label.id);
    });
    let mut idle = TextWarp::new(WarpStyle::ALL[0]);
    idle.bend = 0.0;
    let on = warp.is_some();
    let w = warp.as_mut().unwrap_or(&mut idle);
    ui.add_enabled_ui(on, |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(&mut w.vertical, false, "Horizontal");
            ui.radio_value(&mut w.vertical, true, "Vertical");
        });
        percent(ui, "Bend", &mut w.bend);
        percent(ui, "Horizontal Distortion", &mut w.h_distort);
        percent(ui, "Vertical Distortion", &mut w.v_distort);
    });
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut WarpDialog) -> Outcome {
    // Switching or closing the document abandons the preview.
    let current = app.tab().map(|t| t.id);
    if app.preview.as_ref().map(|p| p.tab) != current {
        return Outcome::Close;
    }
    let before = d.warp;
    let mut choice = None;
    let keyboard = Keyboard::start(ctx, "Warp Text");
    let window = Window::new("Warp Text")
        .collapsible(false)
        .resizable(false)
        .default_pos(egui::pos2(90.0, 90.0))
        .pivot(Align2::LEFT_TOP)
        .show(ctx, |ui| {
            choice = beside(ui, 330.0, "OK", |ui| controls(ui, &mut d.warp));
        });
    let layer = window.map(|w| w.response.layer_id);
    choice = keyboard.answer(ctx, layer).or(choice);
    match choice {
        Some(true) => {
            let was = app
                .preview
                .as_ref()
                .and_then(|p| p.base.layer(d.id))
                .and_then(|l| match &l.props.kind {
                    LayerKind::Text(spec) => spec.warp,
                    _ => None,
                });
            if was == d.warp {
                app.cancel_preview();
                return Outcome::Close;
            }
            let change = apply(d.id, d.warp, app.fonts.clone());
            app.commit_preview(ctx, "Warp Text", move |doc| {
                change(doc);
                true
            });
            Outcome::Close
        }
        Some(false) => {
            app.cancel_preview();
            Outcome::Close
        }
        None => {
            if d.warp != before {
                let op = apply(d.id, d.warp, app.fonts.clone());
                app.update_preview(ctx, Arc::new(op));
            }
            Outcome::Keep
        }
    }
}
