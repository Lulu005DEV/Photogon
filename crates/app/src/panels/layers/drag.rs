//! Renaming in place, and what a drag from a row carries.

use std::sync::Arc;

use egui::{DragAndDrop, Key, Response, TextEdit, Ui};
use photogon_core::LayerId;
use photogon_core::doc::{LayerClip, Row};

use super::select as picking;
use crate::app::PhotogonApp;
use crate::dialogs::EffectKind;

/// Layers being dragged, for the list, the footer and other documents.
#[derive(Clone)]
pub struct LayerDrag {
    /// The tab they come from.
    pub from: u64,
    pub ids: Vec<LayerId>,
    /// Where on their picture the Move tool took hold of them.
    pub grab: Option<(f32, f32)>,
    /// Selected pixels carried off as a layer, in place of `ids`.
    pub pixels: Option<Arc<LayerClip>>,
}

impl LayerDrag {
    /// The layers, while the document they come from is still in front.
    pub(super) fn own(&self, app: &PhotogonApp) -> Option<&[LayerId]> {
        let here = app.tab().is_some_and(|t| t.id == self.from);
        (here && self.pixels.is_none()).then_some(&self.ids[..])
    }
}

/// A layer mask being dragged by its thumbnail.
#[derive(Clone, Copy)]
pub(super) struct MaskDrag(pub LayerId);

/// A style, or one effect of it, being dragged by its mark or its row.
#[derive(Clone, Copy)]
pub struct StyleDrag {
    pub from: LayerId,
    pub effect: Option<(EffectKind, usize)>,
}

/// The text field in place of the name. Tab goes on to the next layer down,
/// Shift+Tab to the one above.
pub(super) fn rename_field(app: &mut PhotogonApp, ui: &mut Ui, rows: &[Row]) {
    let Some((id, text)) = &mut app.layer_panel.renaming else {
        return;
    };
    let id = *id;
    let width = ui.available_width().max(60.0);
    let edit = ui.add(TextEdit::singleline(text).desired_width(width - 8.0));
    edit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Layer name"));
    if !edit.lost_focus() {
        edit.request_focus();
        return;
    }
    let new = text.trim().to_owned();
    let (cancelled, tab_key, back) = ui.input(|i| {
        (
            i.key_pressed(Key::Escape),
            i.key_pressed(Key::Tab),
            i.modifiers.shift,
        )
    });
    app.layer_panel.renaming = None;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    if !new.is_empty() && !cancelled {
        tab.edit("Name Change", |doc| {
            if let Some(l) = doc.layer_mut(id) {
                l.props.name = new;
            }
        });
    }
    if !tab_key || cancelled {
        return;
    }
    let at = rows.iter().position(|r| r.id == id);
    let next = at.and_then(|i| if back { i.checked_sub(1) } else { Some(i + 1) });
    let next = next.and_then(|i| rows.get(i)).map(|r| r.id);
    if let Some(layer) = next.and_then(|id| tab.doc.layer(id))
        && !layer.is_background()
    {
        app.layer_panel.renaming = Some((layer.id, layer.props.name.clone()));
    }
}

/// Carries the picked layers, or the one under the pointer if it is not one
/// of them, which is then picked.
pub(super) fn start(app: &mut PhotogonApp, response: &Response, id: LayerId, picked: &[LayerId]) {
    let Some(from) = app.tab().map(|t| t.id) else {
        return;
    };
    // A drag that has reached another document is about the first one's
    // layers, whatever row now sits where it began.
    let carried = DragAndDrop::payload::<LayerDrag>(&response.ctx);
    if carried.is_some_and(|d| d.from != from) {
        return;
    }
    if response.drag_started()
        && !picked.contains(&id)
        && let Some(tab) = app.tabs.get_mut(app.current)
    {
        picking::click(tab, &[], id, egui::Modifiers::NONE);
    }
    if response.dragged() {
        let ids = if picked.contains(&id) {
            picked.to_vec()
        } else {
            vec![id]
        };
        response.dnd_set_drag_payload(LayerDrag {
            from,
            ids,
            grab: None,
            pixels: None,
        });
    }
}

pub(super) fn mask(response: &Response, from: LayerId) {
    if response.dragged() {
        response.dnd_set_drag_payload(MaskDrag(from));
    }
}

pub(super) fn style(response: &Response, from: LayerId, effect: Option<(EffectKind, usize)>) {
    if response.dragged() {
        response.dnd_set_drag_payload(StyleDrag { from, effect });
    }
}
