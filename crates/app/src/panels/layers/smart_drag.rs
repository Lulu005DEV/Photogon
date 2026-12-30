//! Dragging smart filters: to another place in their list, onto another smart
//! object, or into the bin.

use egui::{DragAndDrop, Rect, Response, Ui};
use photogon_core::doc::{SmartFilter, SmartSpec};
use photogon_core::{LayerId, LayerKind};

use super::row::Place;
use crate::app::PhotogonApp;
use crate::session::Tab;
use crate::theme;

/// A smart filter being dragged, or all of a layer's.
#[derive(Clone, Copy)]
pub(super) struct FilterDrag {
    pub from: LayerId,
    pub index: Option<usize>,
}

/// Where a line was drawn. `None` is the line above the filters.
pub(super) struct Spot {
    pub layer: LayerId,
    pub index: Option<usize>,
    pub rect: Rect,
}

pub(super) fn spec(tab: &Tab, id: LayerId) -> Option<&SmartSpec> {
    match &tab.doc.layer(id)?.props.kind {
        LayerKind::Smart(s) => Some(s),
        _ => None,
    }
}

pub(super) fn carry(response: &Response, from: LayerId, index: Option<usize>) {
    if response.dragged() {
        response.dnd_set_drag_payload(FilterDrag { from, index });
    }
}

/// Takes what a drag carries off its layer.
pub(super) fn remove(tab: &mut Tab, drag: FilterDrag) {
    tab.edit("Delete Smart Filter", |doc| {
        doc.edit_smart_filters(drag.from, |list| match drag.index {
            Some(i) if i < list.len() => {
                list.remove(i);
            }
            Some(_) => {}
            None => list.clear(),
        })
    });
}

/// Lets go of a filter over the list: on another place of its own list it
/// changes the order, on another smart object it goes there, with Alt as a
/// copy.
pub(super) fn drop(app: &mut PhotogonApp, ui: &Ui, places: &[Place], spots: &[Spot]) {
    let ctx = ui.ctx().clone();
    let Some(drag) = DragAndDrop::payload::<FilterDrag>(&ctx) else {
        return;
    };
    let (at, released, copy) = ctx.input(|i| {
        let p = &i.pointer;
        (p.interact_pos(), p.any_released(), i.modifiers.alt)
    });
    let Some((at, tab)) = at.zip(app.tabs.get_mut(app.current)) else {
        return;
    };
    let count = |id| spec(tab, id).map(|s| s.filters.len());
    let line = spots.iter().find(|s| s.rect.contains(at));
    let (layer, to, mark) = match line {
        Some(s) => {
            let above = at.y < s.rect.center().y && s.index.is_some();
            let to = s.index.map_or(usize::MAX, |i| i + usize::from(above));
            let y = if above { s.rect.top() } else { s.rect.bottom() };
            (s.layer, to, Err(y))
        }
        None => match places.iter().find(|p| p.rect.contains(at)) {
            Some(p) if count(p.row.id).is_some() => (p.row.id, usize::MAX, Ok(p.rect)),
            _ => return,
        },
    };
    let color = (2.0, theme::accent());
    match mark {
        Ok(rect) => {
            let inside = egui::StrokeKind::Inside;
            ui.painter().rect_stroke(rect, 2.0, color, inside);
        }
        Err(y) => {
            ui.painter().hline(ui.clip_rect().x_range(), y, color);
        }
    }
    if released {
        DragAndDrop::clear_payload(&ctx);
        give(tab, *drag, layer, to, copy);
    }
}

/// Puts the filters a drag carries at place `to` of a layer's list.
fn give(tab: &mut Tab, drag: FilterDrag, onto: LayerId, to: usize, copy: bool) {
    let Some(from) = spec(tab, drag.from).map(|s| s.filters.clone()) else {
        return;
    };
    let same = drag.from == onto;
    if same && drag.index.is_none() {
        return;
    }
    let moving: Vec<SmartFilter> = match drag.index {
        Some(i) => from.get(i).cloned().into_iter().collect(),
        None => from,
    };
    let label = match (same, copy) {
        (true, false) => "Smart Filter Order",
        (_, true) => "Duplicate Smart Filter",
        _ => "Move Smart Filter",
    };
    tab.edit(label, |doc| {
        doc.edit_smart_filters(onto, |list| {
            let mut to = to.min(list.len());
            if let (true, false, Some(i)) = (same, copy, drag.index) {
                list.remove(i);
                to -= usize::from(i < to);
            }
            list.splice(to..to, moving);
        });
        if !same && !copy {
            doc.edit_smart_filters(drag.from, |list| match drag.index {
                Some(i) => {
                    list.remove(i);
                }
                None => list.clear(),
            });
        }
    });
}
