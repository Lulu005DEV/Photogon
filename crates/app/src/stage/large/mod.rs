//! The windows of Blur Gallery, Lens Blur and Lighting Effects.

mod begin;
mod blur_draw;
mod blur_hold;
mod blur_pins;
mod blur_side;
mod lens;
mod light_pins;
mod light_side;
mod look;
mod maps;

pub use begin::{begin, edit, has};
use egui::{CentralPanel, Context, Frame, Key, Panel, ScrollArea, Ui};
use photogon_core::doc::SmartWork;
use photogon_core::filter::window::Large;
use photogon_core::{Document, LayerId};

use super::{Easel, Next, Stage, foot};
use crate::app::PhotogonApp;
use crate::theme;
use crate::tools::Tool;
use look::Look;

pub use blur_pins::{Kind, Pin};
pub use maps::Source;

pub struct Work {
    tab: u64,
    layer: LayerId,
    /// The smart filter whose settings these are.
    edits: Option<usize>,
    /// The picture as it was, to take channels from.
    doc: Document,
    pub easel: Easel,
    pub look: Look,
    pub large: Large,
    past: Vec<Large>,
    ahead: Vec<Large>,
    pub blur: blur_pins::State,
    pub light: light_pins::State,
    /// Where the depth map or the bumps come from.
    pub source: Source,
}

const STEPS: usize = 100;

/// Does the work to a layer, or gives it to one of its smart filters.
fn put(doc: &mut Document, layer: LayerId, edits: Option<usize>, work: Large) -> bool {
    let work = SmartWork::from(work);
    match edits {
        Some(i) => doc.edit_smart_filters(layer, |list| {
            if let Some(f) = list.get_mut(i) {
                f.work = work;
            }
        }),
        None => doc.apply_work(layer, &work),
    }
}

impl Work {
    /// The settings as they were can be had back.
    pub fn note_step(&mut self) {
        if self.past.last() == Some(&self.large) {
            return;
        }
        self.ahead.clear();
        self.past.push(self.large.clone());
        if self.past.len() > STEPS {
            self.past.remove(0);
        }
    }

    fn step(&mut self, back: bool) {
        let (from, to) = if back {
            (&mut self.past, &mut self.ahead)
        } else {
            (&mut self.ahead, &mut self.past)
        };
        if let Some(then) = from.pop() {
            to.push(std::mem::replace(&mut self.large, then));
            self.blur.pick = None;
            self.light.pick = 0;
            self.look.touch();
        }
    }

    fn hint(&self) -> &'static str {
        match self.large {
            Large::BlurGallery(_) => {
                "Click the picture to add a pin, drag a pin to move it, Delete removes it."
            }
            Large::LensBlur(_) => "With a depth map, click what should be sharp.",
            _ => "Drag the lamp, the place it is aimed at, or the edge of its light.",
        }
    }
}

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, w: &mut Work) -> Next {
    let ctx = ui.ctx().clone();
    let mut asked = foot::keys(&ctx, &mut w.easel, app.dialog.is_none());
    for (key, _) in std::mem::take(&mut asked.keys) {
        if matches!(key, Key::Delete | Key::Backspace) {
            w.remove();
        } else if key == Key::P {
            w.look.preview = !w.look.preview;
        }
    }
    let steps = (!w.past.is_empty(), !w.ahead.is_empty());
    let (name, hint) = (w.large.name(), w.hint());
    foot::show(ui, &mut w.easel, name, hint, steps, &mut asked);
    let before = w.large.clone();
    Panel::right("large-side")
        .exact_size(290.0)
        .resizable(false)
        .show(ui, |ui| {
            ui.add_space(4.0);
            ui.checkbox(&mut w.look.preview, "Preview")
                .on_hover_text("P");
            ui.separator();
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match w.large {
                    Large::BlurGallery(_) => blur_side::show(ui, w),
                    Large::LensBlur(_) => lens::side(ui, w),
                    _ => light_side::show(ui, w),
                });
        });
    if w.large != before {
        // A slider that is still held makes one step of all its movement.
        let held = ctx.input(|i| i.pointer.any_down() && !i.pointer.any_pressed());
        if !held && w.past.last() != Some(&before) {
            w.ahead.clear();
            w.past.push(before);
        }
        w.look.touch();
    }
    CentralPanel::default()
        .frame(Frame::NONE.fill(theme::surround()))
        .show(ui, |ui| middle(app, ui, w));
    if asked.undo || asked.redo {
        w.step(asked.undo);
    }
    let whom = (w.layer, w.edits);
    w.look.pump(app, &ctx, whom, &w.large);
    match asked.answer {
        Some(true) => {
            finish(app, &ctx, w);
            Next::Close
        }
        Some(false) => Next::Close,
        None => Next::Keep,
    }
}

fn middle(app: &PhotogonApp, ui: &mut Ui, w: &mut Work) {
    let size = (w.doc.width as f32, w.doc.height as f32);
    let prefs = &app.settings.view;
    let shown = w.easel.show(ui, prefs, size, Tool::Brush, "Filter preview");
    w.look.draw(&shown, size);
    match w.large {
        Large::BlurGallery(_) => {
            blur_hold::pointers(w, &shown);
            blur_draw::draw(w, &shown);
        }
        Large::LensBlur(_) => lens::pointers(w, &shown),
        _ => {
            light_pins::pointers(w, &shown);
            light_pins::draw(w, &shown);
        }
    }
}

fn finish(app: &mut PhotogonApp, ctx: &Context, w: &Work) {
    if app.tab().is_none_or(|t| t.id != w.tab) {
        return;
    }
    let (layer, edits, work) = (w.layer, w.edits, w.large.clone());
    let name = work.name();
    if edits.is_none() {
        if work.is_nothing() {
            return;
        }
        let kept = SmartWork::from(work.clone());
        app.record_work(&kept);
        app.last_filter = Some((name, kept));
    }
    app.edit_job(ctx, name, move |doc| put(doc, layer, edits, work));
}
