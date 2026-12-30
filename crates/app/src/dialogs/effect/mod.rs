//! The window for an adjustment or filter, previewing on the canvas.

mod work;

pub use work::Effect;

use egui::{Align2, Context, Window};
use photogon_core::adjust::{Adjustment, Histogram};
use photogon_core::filter::Filter;
use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::{Depth, Document, LayerId};

use super::effect_preview::finish;
use super::filter_pane::Subject;
use super::{FilterPane, Outcome, camera_panel, gallery, workbench};
use crate::app::PhotogonApp;
use crate::panels::{self, adjust_load, adjust_session::Session};
use crate::widgets::Keyboard;

pub struct EffectDialog {
    pub title: &'static str,
    pub effect: Effect,
    pub histogram: Option<Histogram>,
    /// The effect runs on the layer's mask instead of its pixels.
    pub on_mask: bool,
    /// These are the settings of a smart filter that is there already.
    pub edits: Option<(LayerId, usize)>,
    /// The picture gets this depth afterwards, as the named step: HDR Toning on
    /// the way from 32 bits.
    pub then: Option<(Depth, &'static str)>,
    /// All of the picture as one layer, for that.
    pub flat: Option<Box<Document>>,
    pub session: Session,
    /// The small preview of a filter.
    pub pane: FilterPane,
    preview: bool,
    /// The preview needs recomputing.
    pub(super) stale: bool,
    /// Only this part was worked out so far.
    pub(super) partial: bool,
    pub(super) changed_at: f64,
}

impl EffectDialog {
    pub fn new(title: &'static str, effect: Effect, histogram: Option<Histogram>) -> Self {
        Self {
            title,
            effect,
            histogram,
            on_mask: false,
            edits: None,
            then: None,
            flat: None,
            session: Session::default(),
            pane: FilterPane::default(),
            preview: true,
            stale: true,
            partial: false,
            changed_at: 0.0,
        }
    }

    /// The table filter being set up, for the handles drawn on the canvas.
    pub fn fx(&self) -> Option<&Fx> {
        match &self.effect {
            Effect::Filter(Filter::Fx(fx)) => Some(fx),
            _ => None,
        }
    }

    pub fn fx_mut(&mut self) -> Option<&mut Fx> {
        match &mut self.effect {
            Effect::Filter(Filter::Fx(fx)) => Some(fx),
            _ => None,
        }
    }

    /// What the settings do to a picture.
    pub(super) fn work(&self) -> impl Fn(&mut Document) -> bool + Send + Sync + use<> {
        let (effect, on_mask, edits) = (self.effect.clone(), self.on_mask, self.edits);
        let then = self.then;
        move |doc| match (then, edits) {
            (Some((depth, _)), _) => {
                super::merge_all(doc);
                // All of the picture changes its depth, not only what is selected.
                let selection = doc.selection.take();
                let done = effect.apply(doc);
                doc.set_depth(depth);
                doc.selection = selection;
                done
            }
            (None, Some((id, i))) => effect.replace(doc, id, i),
            (None, None) => effect.apply_masked(doc, on_mask),
        }
    }

    /// Call after the settings were changed from outside the dialog.
    pub fn changed(&mut self) {
        self.stale = true;
    }

    /// Whether the dialog has a small picture showing what is chosen.
    fn has_picture(&self) -> bool {
        matches!(self.effect, Effect::Adjust(Adjustment::ReplaceColor(_)))
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut EffectDialog) -> Outcome {
    // Switching or closing the document abandons the preview.
    let current = app.tab().map(|t| t.id);
    if app.preview.as_ref().map(|p| p.tab) != current {
        return Outcome::Close;
    }
    if let Some(tab) = app.tab() {
        d.session.is_in(&tab.doc.info.mode);
    }
    let mut choice = None;
    if (d.has_picture() || d.session.wants_picture()) && d.session.picture.is_none() {
        // Sample the picture as it was, not as the preview now shows it.
        if let (Some(p), Some(tab)) = (&app.preview, app.tab()) {
            d.session.show_picture(&p.base, &tab.colors());
        }
    }
    let keyboard = Keyboard::start(ctx, d.title);
    if workbench::wanted(&d.effect) {
        let (layer, choice) = workbench::show(app, ctx, d);
        let choice = keyboard.answer(ctx, layer).or(choice);
        return finish(app, ctx, d, choice);
    }
    let window = Window::new(d.title)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::LEFT_TOP, egui::vec2(60.0, 100.0))
        .movable(true)
        .show(ctx, |ui| {
            if matches!(d.effect, Effect::Adjust(_)) {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(CONTROLS);
                        controls(ui, d);
                    });
                    ui.vertical(|ui| {
                        choice = super::choice(ui, "OK");
                        preview_box(app, ui, d);
                    });
                });
                return;
            }
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| pane(app, ui, d));
                ui.vertical(|ui| {
                    choice = super::choice(ui, "OK");
                    preview_box(app, ui, d);
                });
            });
            controls(ui, d);
        });
    if let Effect::Adjust(a) = &mut d.effect {
        d.stale |= adjust_load::answer_load(app.picker.as_mut(), &mut d.session, a);
        panels::auto_options::sync(app, &mut d.session);
    }
    let layer = window.map(|w| w.response.layer_id);
    let choice = keyboard.answer(ctx, layer).or(choice);
    finish(app, ctx, d, choice)
}

/// The width of an adjustment's controls.
const CONTROLS: f32 = 300.0;

pub(super) fn controls(ui: &mut egui::Ui, d: &mut EffectDialog) {
    d.stale |= match &mut d.effect {
        Effect::Adjust(a) => panels::adjust::controls(ui, a, d.histogram.as_ref(), &mut d.session),
        Effect::Filter(Filter::Fx(fx)) if fx.kind == FxKind::CameraRaw => {
            camera_panel::controls(ui, fx)
        }
        Effect::Filter(f) => panels::filter::controls(ui, f),
        Effect::Stack(g) => gallery::settings(ui, g),
    };
}

pub(super) fn preview_box(app: &mut PhotogonApp, ui: &mut egui::Ui, d: &mut EffectDialog) {
    if ui.checkbox(&mut d.preview, "Preview").changed() {
        app.show_preview_on_canvas(d.preview);
    }
}

/// The filter on a piece of the layer. A smart object shows what its filters
/// have made of it, as the canvas does.
pub(super) fn pane(app: &PhotogonApp, ui: &mut egui::Ui, d: &mut EffectDialog) {
    let Some(p) = &app.preview else {
        return;
    };
    let base = d.flat.as_deref().unwrap_or(&p.base);
    let Some(layer) = base.active else {
        return;
    };
    let subject = Subject {
        before: base,
        after: p.result.as_ref().unwrap_or(base),
        count: p.count,
        layer,
        on_mask: d.on_mask,
        colors: app.tab().map(|t| t.colors()).unwrap_or_default(),
    };
    d.pane.show(ui, &subject);
}
