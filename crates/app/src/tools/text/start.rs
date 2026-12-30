//! Starting to edit text: under the pointer, new, or a whole layer.

use photogon_core::doc::{IDENTITY, ParaStyle};
use photogon_core::{Document, Layer, LayerId, LayerKind};

use super::{Drag, TextSession, editing, finish_text, index_under, text_at};
use crate::app::PhotogonApp;
use crate::tools::{Pointer, Tool};

/// The active layer, if it is an ordinary one with nothing on it yet.
fn empty_layer(doc: &Document) -> Option<LayerId> {
    let layer = doc.active_layer()?;
    let plain = matches!(layer.props.kind, LayerKind::Raster) && !layer.is_background();
    (plain && !layer.props.locks.pixels && layer.pixel_bounds().is_empty()).then_some(layer.id)
}

/// Starts editing the text under the point, or a new text layer.
pub(super) fn begin(app: &mut PhotogonApp, p: Pointer) {
    let fonts = app.fonts.clone();
    let (mask, vertical) = match app.tools.current {
        Tool::TypeMask => (true, false),
        Tool::VerticalText => (false, true),
        Tool::VerticalTypeMask => (true, true),
        _ => (false, false),
    };
    let hit = app
        .tab()
        .and_then(|t| text_at(&t.doc, &fonts, p.x as i32, p.y as i32).map(|id| (id, t)));
    if let Some((id, t)) = hit
        && !mask
        && t.doc.layer(id).is_some_and(|l| l.props.locks.pixels)
    {
        app.notice("That text layer has its pixels locked.");
        return;
    }
    let existing = hit.filter(|_| !mask).map(|(id, _)| id);
    let mut spec = app.tools.options.text.clone();
    spec.color = app.foreground;
    spec.vertical = vertical;
    if app.tools.options.text_para != ParaStyle::default() {
        spec.paras = vec![app.tools.options.text_para];
    }
    spec.transform = [
        1.0,
        0.0,
        0.0,
        1.0,
        f64::from(p.x.round()),
        f64::from(p.y.round()),
    ];
    let line = existing
        .is_none()
        .then(|| super::on_path::line_at(app, (p.x, p.y)));
    let along = line.flatten();
    let on_line = along.is_some();
    if on_line {
        (spec.transform, spec.on_path) = (IDENTITY, along);
    }
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    tab.finish_gesture();
    let (layer, drag) = match existing {
        Some(id) => {
            tab.doc.active = Some(id);
            (id, Some(Drag::Select))
        }
        None => {
            tab.begin_gesture("Type Tool");
            let name = tab.doc.unique_name("Text");
            let kind = LayerKind::Text(Box::new(spec));
            let id = match empty_layer(&tab.doc) {
                // As in Photoshop, an empty layer becomes the text.
                Some(id) => {
                    if let Some(layer) = tab.doc.layer_mut(id) {
                        (layer.props.kind, layer.props.name) = (kind, name);
                    }
                    id
                }
                None => {
                    let id = tab.doc.allocate_id();
                    let id = tab.doc.insert_above_active(Layer::new(id, name, kind));
                    tab.doc.stand_on_board(id, (p.x, p.y));
                    id
                }
            };
            // Along a path there is no box to pull open.
            (id, (!on_line).then_some(Drag::Box((p.x, p.y))))
        }
    };
    let tab_id = tab.id;
    let mut session = TextSession::new(layer, tab_id, 0, mask);
    session.drag = drag;
    if existing.is_none() {
        session.pending = app.tools.options.text_chars.clone();
    }
    app.tools.text = Some(session);
    if existing.is_some() {
        if let Some(index) = index_under(app, p.x, p.y)
            && let Some(s) = app.tools.text.as_mut()
        {
            s.put(index, false);
        }
        let end = editing(app).map(|(_, _, s)| s.char_count());
        if let (Some(end), Some(s)) = (end, app.tools.text.as_mut()) {
            s.caret = s.caret.min(end);
            s.anchor = s.caret;
        }
    }
}

/// Starts editing a text layer with the Type tool, all its text selected.
pub fn edit_text_layer(app: &mut PhotogonApp, id: LayerId) {
    finish_text(app);
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let Some(LayerKind::Text(spec)) = tab.doc.layer(id).map(|l| &l.props.kind) else {
        return;
    };
    if tab.doc.layer(id).is_some_and(|l| l.props.locks.pixels) {
        app.notice("That text layer has its pixels locked.");
        return;
    }
    let (end, vertical) = (spec.char_count(), spec.vertical);
    tab.finish_gesture();
    tab.doc.active = Some(id);
    tab.chosen = vec![id];
    let mut session = TextSession::new(id, tab.id, end, false);
    session.anchor = 0;
    app.tools.select(if vertical {
        Tool::VerticalText
    } else {
        Tool::Text
    });
    app.tools.text = Some(session);
}

/// Type > Paste Placeholder Text.
pub fn insert_placeholder(app: &mut PhotogonApp) {
    let boxed = editing(app).is_some_and(|(_, _, s)| s.box_width.is_some());
    let text = app.settings.placeholder.text(boxed).to_owned();
    super::insert_text(app, &text);
}

/// Gives text that was only just started its placeholder, all selected, so
/// that typing takes its place.
pub(super) fn fill_new(app: &mut PhotogonApp) {
    let fresh = app.tools.text.as_ref().is_some_and(|s| !s.mask)
        && editing(app).is_some_and(|(_, _, s)| s.text.is_empty());
    if !fresh || !app.settings.placeholder.fill {
        return;
    }
    insert_placeholder(app);
    let end = editing(app).map_or(0, |(_, _, s)| s.char_count());
    if let Some(s) = app.tools.text.as_mut() {
        (s.anchor, s.caret) = (0, end);
    }
}
