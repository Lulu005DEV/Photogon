//! Select and Mask (basic): the whole window given over to the edge of a
//! selection. The picture is the preview; tools are on the left, settings
//! on the right. Classical matting throughout (see `segment::matte`).

mod bar;
mod brushing;
mod canvas;
mod output;
mod prefs;
mod session;
mod side;
mod strokes;
mod tip;
mod veil;
mod work;

pub use brushing::Brushing;
pub use output::Output;
pub use prefs::{Look, Prefs};
pub use session::Session;

use egui::{CentralPanel, Context, Frame, Panel, Ui};

use crate::app::PhotogonApp;
use crate::theme;

/// Opens the workspace on the front picture.
pub fn begin(app: &mut PhotogonApp, ctx: &Context) {
    app.end_sessions();
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    tab.finish_gesture();
    let (id, doc, on_mask) = (tab.id, tab.doc.clone(), tab.mask_target().is_some());
    let prefs = app.tools.options.refine;
    app.jobs.spawn(ctx, "Select and Mask", move || {
        let session = Session::prepare(id, doc, on_mask, prefs);
        Box::new(move |app: &mut PhotogonApp| {
            if app.tab().is_some_and(|t| t.id == id) && app.preview.is_none() {
                app.tools.reset();
                app.begin_preview();
                app.refining = Some(Box::new(session));
            }
        })
    });
}

/// Leaves without changing anything.
pub fn cancel(app: &mut PhotogonApp) {
    if app.refining.take().is_some() {
        app.cancel_preview();
    }
}

/// The settings are kept for the next time only when asked for.
fn keep_settings(app: &mut PhotogonApp, prefs: Prefs) {
    app.tools.options.refine = if prefs.remember {
        prefs
    } else {
        Prefs::default()
    };
}

fn accept(app: &mut PhotogonApp, ctx: &Context) {
    let Some(session) = app.refining.take() else {
        return;
    };
    app.cancel_preview();
    keep_settings(app, session.prefs);
    output::run(app, ctx, *session);
}

/// Draws the workspace in place of everything else. False when it is not
/// open.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui) -> bool {
    if app.refining.is_none() {
        return false;
    }
    let ctx = ui.ctx().clone();
    bar::keys(app, &ctx);
    Panel::top("refine-bar")
        .exact_size(34.0)
        .show(ui, |ui| bar::options(app, ui));
    Panel::bottom("refine-status")
        .exact_size(24.0)
        .show(ui, |ui| bar::status(app, ui));
    Panel::left("refine-tools")
        .exact_size(46.0)
        .resizable(false)
        .show(ui, |ui| bar::tools(app, ui));
    let choice = Panel::right("refine-side")
        .exact_size(286.0)
        .resizable(false)
        .show(ui, |ui| side::show(app, ui))
        .inner;
    CentralPanel::default()
        .frame(Frame::NONE.fill(theme::surround()))
        .show(ui, |ui| canvas::show(app, ui));
    work::pump(app, &ctx);
    match choice {
        Some(true) => accept(app, &ctx),
        Some(false) => cancel(app),
        None => {}
    }
    true
}
