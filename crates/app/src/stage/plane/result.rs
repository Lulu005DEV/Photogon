//! What the Vanishing Point window shows and leaves behind.

use super::*;
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use photogon_core::Document;

/// Puts the layer as it is now on the canvas.
pub(super) fn show_result(app: &mut PhotogonApp, w: &Work) {
    let Some(tab) = app.tabs.iter_mut().find(|t| t.id == w.tab) else {
        return;
    };
    tab.view = View {
        fit_pending: false,
        ..w.easel.view
    };
    if let Some(l) = tab.doc.layer_mut(w.layer) {
        let same = l.props.offset == (0, 0) && l.pixels.same_as(&w.pixels);
        if !same {
            l.props.offset = (0, 0);
            l.pixels = w.pixels.clone();
        }
    }
}

pub(super) fn finish(app: &mut PhotogonApp, w: &mut Work, keep: bool) {
    w.lay_down();
    let changed = w.steps.past().iter().any(|m| !m.pixels.same_as(&w.pixels));
    show_result(app, w);
    let made: Option<Document> = app.tab().filter(|t| t.id == w.tab).map(|t| t.doc.clone());
    app.cancel_preview();
    let Some(tab) = app.tabs.iter_mut().find(|t| t.id == w.tab) else {
        return;
    };
    tab.view = w.was;
    let (true, Some(mut made)) = (keep, made) else {
        return;
    };
    if !changed && tab.doc.extras.planes == w.planes {
        return;
    }
    if !changed {
        made = tab.doc.clone();
    }
    made.extras.planes.clone_from(&w.planes);
    tab.edit("Vanishing Point", |doc| *doc = made);
}
