//! Working out the filling away from the window's own thread, and keeping it.

use egui::Context;
use photogon_ai::Model;
use photogon_core::paint::{Filler, refill};

use super::Work;
use crate::app::PhotogonApp;
use crate::models::fill::ByModel;
use crate::stage::Stage;

/// The model, if the window is set to use it.
fn by_model(app: &PhotogonApp, w: &Work) -> Option<ByModel> {
    let on = w.by_model == Some(true);
    on.then(|| app.model(Model::Fill))
        .flatten()
        .map(ByModel::new)
}

/// Works the filling out again when something changed and nothing is being
/// painted, one run at a time.
pub(super) fn pump(app: &mut PhotogonApp, ctx: &Context, w: &mut Work) {
    if !w.stale || w.running || ctx.input(|i| i.pointer.any_down()) {
        return;
    }
    (w.stale, w.running) = (false, true);
    let (tab, doc, layer) = (w.tab, w.doc.clone(), w.layer);
    let (hole, sample, how) = (w.hole.clone(), w.sample.clone(), w.how);
    let model = by_model(app, w);
    app.jobs.spawn(ctx, "Content-Aware Fill", move || {
        let by = model.as_ref().map(|m| m as &dyn Filler);
        let made = refill(&doc, layer, &hole, Some(&sample), &how, by);
        let problem = model.and_then(|m| m.problem());
        Box::new(move |app: &mut PhotogonApp| {
            let Some(Stage::Refill(w)) = &mut app.stage else {
                return;
            };
            if w.tab != tab {
                return;
            }
            w.running = false;
            w.note = if made.is_some() {
                ""
            } else {
                "There is nothing to copy from: paint more of the sampling area."
            };
            w.result = made;
            w.patch = None;
            if let Some(problem) = problem {
                app.status = problem;
            }
        })
    });
}

/// Fills now and goes on with the filled picture.
pub(super) fn apply(app: &mut PhotogonApp, w: &mut Work) {
    let Some(made) = &w.result else {
        return;
    };
    let before = w.doc.clone();
    if made.put(&mut w.doc, w.layer, w.to).is_none() {
        return;
    }
    app.cancel_preview();
    if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == w.tab) {
        tab.doc = w.doc.clone();
        tab.conclude("Content-Aware Fill", &before);
        w.doc = tab.doc.clone();
    }
    app.begin_preview();
    if let Some(tab) = app.tab_mut() {
        tab.doc.selection = None;
    }
    w.layer = w.doc.active.unwrap_or(w.layer);
    (w.result, w.base, w.patch) = (None, None, None);
    w.stale = true;
}

pub(super) fn finish(app: &mut PhotogonApp, ctx: &Context, w: &mut Work, keep: bool) {
    app.cancel_preview();
    if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == w.tab) {
        tab.view = w.was;
    }
    if !keep {
        return;
    }
    let (layer, to) = (w.layer, w.to);
    // What is on screen may not be the newest yet.
    if !w.stale && !w.running {
        if let (Some(made), Some(tab)) = (w.result.take(), app.tab_mut()) {
            tab.edit("Content-Aware Fill", |doc| made.put(doc, layer, to));
        }
        return;
    }
    let (hole, sample, how) = (w.hole.clone(), w.sample.clone(), w.how);
    let model = by_model(app, w);
    app.edit_job(ctx, "Content-Aware Fill", move |doc| {
        let by = model.as_ref().map(|m| m as &dyn Filler);
        let made = refill(doc, layer, &hole, Some(&sample), &how, by);
        made.and_then(|m| m.put(doc, layer, to)).is_some()
    });
}
