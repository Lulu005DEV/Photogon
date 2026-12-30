//! Starting, updating and ending a text session, and the per-frame editor.

use egui::Context;
use photogon_core::doc::TextSpec;
use photogon_core::select::SelectOp;
use photogon_core::{LayerId, LayerKind};

use super::{auto_name, editing, keys};
use crate::app::PhotogonApp;

/// Changes the text layer being edited and redraws it.
pub fn update_text(app: &mut PhotogonApp, id: LayerId, change: impl FnOnce(&mut TextSpec)) {
    let fonts = app.fonts.clone();
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    tab.begin_gesture("Edit Type Layer");
    let session = app.tools.text.as_mut().filter(|s| s.layer == id);
    if let Some(layer) = tab.doc.layer_mut(id)
        && !layer.props.locks.pixels
        && let LayerKind::Text(spec) = &mut layer.props.kind
    {
        let before = spec.as_ref().clone();
        change(spec);
        fonts.library().fit(spec);
        if let Some(s) = session.filter(|_| before != **spec) {
            s.steps.note((s.caret, s.anchor), &before, spec);
        }
        if let Some(name) = auto_name::follow(&layer.props.name, &before.text, &spec.text) {
            layer.props.name = name;
        }
        let plane = fonts.library().render(spec);
        tab.doc.set_drawn(id, plane);
    }
}

pub fn spec_of(app: &PhotogonApp, id: LayerId) -> Option<TextSpec> {
    match &app.tab()?.doc.layer(id)?.props.kind {
        LayerKind::Text(spec) => Some(spec.as_ref().clone()),
        _ => None,
    }
}

/// Keeps the layout the caret and selection are drawn from up to date.
pub(super) fn refresh_layout(app: &mut PhotogonApp) {
    let Some(spec) = app.tools.text.as_ref().and_then(|s| spec_of(app, s.layer)) else {
        return;
    };
    let current = app
        .tools
        .text
        .as_ref()
        .and_then(|s| s.layout.as_ref())
        .is_some_and(|(old, _)| *old == spec);
    if current {
        return;
    }
    let layout = app.fonts.library().layout(&spec);
    if let Some(s) = app.tools.text.as_mut() {
        let end = spec.char_count();
        (s.caret, s.anchor) = (s.caret.min(end), s.anchor.min(end));
        s.layout = Some((spec, layout));
    }
}

/// Ends editing, keeping the result. Empty new text leaves no layer behind.
pub fn finish_text(app: &mut PhotogonApp) {
    let Some(session) = app.tools.text.take() else {
        return;
    };
    let fonts = app.fonts.clone();
    let Some(tab) = app.tabs.iter_mut().find(|t| t.id == session.tab) else {
        return;
    };
    let spec = match tab.doc.layer(session.layer).map(|l| &l.props.kind) {
        Some(LayerKind::Text(s)) => Some(s.as_ref().clone()),
        _ => None,
    };
    let empty = spec.as_ref().is_none_or(|s| s.text.trim().is_empty());
    let new = tab
        .gesture_start()
        .is_some_and(|d| d.layer(session.layer).is_none());
    if session.mask {
        // The temporary layer goes; what remains is the selection.
        tab.cancel_gesture();
        if let Some(spec) = spec.filter(|_| !empty) {
            tab.edit("Type Tool", |doc| {
                photogon_core::text::to_selection(
                    doc,
                    &mut fonts.library(),
                    &spec,
                    SelectOp::Replace,
                    0.0,
                );
            });
        }
    } else if empty && new {
        tab.cancel_gesture();
    } else if empty {
        tab.edit("Delete Layer", |doc| doc.remove(session.layer));
    } else {
        tab.finish_gesture();
    }
}

pub fn cancel_text(app: &mut PhotogonApp) {
    if app.tools.text.take().is_some()
        && let Some(tab) = app.tab_mut()
    {
        tab.cancel_gesture();
    }
}

/// Handles the keyboard for the text being edited, once a frame.
pub fn editor(app: &mut PhotogonApp, ctx: &Context) {
    if app.tools.text.is_none() {
        return;
    }
    if editing(app).is_none() {
        app.tools.text = None;
        return;
    }
    keys::handle(app, ctx);
    refresh_layout(app);
    ctx.request_repaint_after(std::time::Duration::from_millis(500));
}
