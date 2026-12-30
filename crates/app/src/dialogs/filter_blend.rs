//! Smart Filter Blending Options: the mode and opacity of one smart filter,
//! shown on the canvas while they are chosen.

use std::sync::Arc;

use egui::{Align2, Context, Window, vec2};
use photogon_core::blend::BlendMode;
use photogon_core::{Document, LayerId, LayerKind};

use super::Outcome;
use super::fill::blending;
use crate::app::PhotogonApp;
use crate::commands::smart::title_of;
use crate::widgets::Keyboard;

pub struct FilterBlend {
    id: LayerId,
    index: usize,
    name: &'static str,
    mode: BlendMode,
    percent: f32,
    preview: bool,
    shown: (BlendMode, f32),
}

fn set(doc: &mut Document, id: LayerId, i: usize, (mode, percent): (BlendMode, f32)) -> bool {
    doc.edit_smart_filters(id, |list| {
        if let Some(f) = list.get_mut(i) {
            (f.blend, f.opacity) = (mode, percent / 100.0);
        }
    })
}

impl FilterBlend {
    /// `None` if there is no such filter.
    pub fn start(app: &mut PhotogonApp, id: LayerId, index: usize) -> Option<Self> {
        let LayerKind::Smart(spec) = &app.tab()?.doc.layer(id)?.props.kind else {
            return None;
        };
        let f = spec.filters.get(index)?;
        let now = (f.blend, (f.opacity * 100.0).round());
        let name = title_of(&f.work);
        app.begin_preview().then_some(Self {
            id,
            index,
            name,
            mode: now.0,
            percent: now.1,
            preview: true,
            shown: now,
        })
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut FilterBlend) -> Outcome {
    let current = app.tab().map(|t| t.id);
    if app.preview.as_ref().map(|p| p.tab) != current {
        return Outcome::Close;
    }
    let title = format!("Blending Options ({})", d.name);
    let before = d.preview;
    let keyboard = Keyboard::start(ctx, &title);
    let mut pressed = None;
    // A window beside the picture, which stays as bright as it is.
    let window = Window::new(&title)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::LEFT_TOP, vec2(60.0, 100.0))
        .movable(true)
        .show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(260.0);
                    blending(ui, "filter-mode", &mut d.mode, &mut d.percent);
                    ui.checkbox(&mut d.preview, "Preview");
                });
                ui.vertical(|ui| pressed = super::choice(ui, "OK"));
            });
        });
    let layer = window.map(|w| w.response.layer_id);
    let choice = keyboard.answer(ctx, layer).or(pressed);
    if d.preview != before {
        app.show_preview_on_canvas(d.preview);
    }
    let now = (d.mode, d.percent);
    let (id, i) = (d.id, d.index);
    match choice {
        Some(true) => {
            app.commit_preview(ctx, "Smart Filter Blending", move |doc| {
                set(doc, id, i, now)
            });
            Outcome::Close
        }
        Some(false) => {
            app.cancel_preview();
            Outcome::Close
        }
        None => {
            if now != d.shown {
                d.shown = now;
                let work = move |doc: &mut Document| {
                    set(doc, id, i, now);
                };
                app.update_preview_final(ctx, Arc::new(work));
            }
            Outcome::Keep
        }
    }
}
