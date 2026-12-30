//! Dropping layers, masks and styles on the list.

use egui::{DragAndDrop, Pos2, Rect, StrokeKind, Ui, vec2};
use photogon_core::LayerId;
use photogon_core::doc::move_mask;

use super::drag::{LayerDrag, MaskDrag, StyleDrag};
use super::row::{EYES, INDENT, Place};
use crate::app::PhotogonApp;
use crate::session::Tab;
use crate::theme;
use crate::workspace::carry_over::{self, Landing};

/// Where dropped layers go.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    parent: Option<LayerId>,
    index: usize,
    /// It becomes the picture in this frame.
    frame: Option<LayerId>,
    /// The line that shows it, or the group's row when it goes inside.
    mark: Mark,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    Line(f32, usize),
    Into(Rect),
}

fn spot(tab: &Tab, places: &[Place], at: Pos2) -> Option<Spot> {
    let doc = &tab.doc;
    let last = places.last()?;
    if at.y >= last.rect.bottom() {
        return Some(Spot {
            parent: None,
            index: 0,
            frame: None,
            mark: Mark::Line(last.rect.bottom(), 0),
        });
    }
    let place = places.iter().rev().find(|p| p.rect.top() <= at.y)?;
    let (id, rect) = (place.row.id, place.rect);
    let part = (at.y - rect.top()) / rect.height();
    let layer = doc.layer(id)?;
    if let photogon_core::LayerKind::Group { children, expanded } = &layer.props.kind {
        let below = !expanded && part > 0.7;
        if part >= 0.3 && !below {
            return Some(Spot {
                parent: Some(id),
                index: children.len(),
                frame: None,
                mark: Mark::Into(rect),
            });
        }
    }
    if layer.frame().is_some() && (0.3..0.7).contains(&part) {
        return Some(Spot {
            parent: None,
            index: 0,
            frame: Some(id),
            mark: Mark::Into(rect),
        });
    }
    let parent = doc.parent_of(id);
    let own = doc.siblings(parent).iter().position(|&x| x == id)?;
    // Rows are listed top first; "below" is a lower index.
    let above = part < 0.5;
    let y = if above { rect.top() } else { rect.bottom() };
    Some(Spot {
        parent,
        index: if above { own + 1 } else { own },
        frame: None,
        mark: Mark::Line(y, place.row.depth),
    })
}

fn paint(ui: &Ui, mark: Mark) {
    let list = ui.clip_rect();
    match mark {
        Mark::Line(y, depth) => {
            let left = list.left() + EYES + depth as f32 * INDENT;
            ui.painter()
                .hline(left..=list.right(), y, (2.0, theme::accent()));
        }
        Mark::Into(rect) => {
            ui.painter()
                .rect_stroke(rect, 2.0, (2.0, theme::accent()), StrokeKind::Inside);
        }
    }
}

fn drop_layers(tab: &mut Tab, ids: &[LayerId], to: Spot, copy: bool) {
    let label = if copy {
        "Duplicate Layer"
    } else {
        "Layer Order"
    };
    let ids = ids.to_vec();
    let placed = tab.edit(label, |doc| {
        let mut moving = ids;
        let mut index = to.index;
        if copy {
            let order = doc.stacked(&moving);
            moving = order.iter().filter_map(|&id| doc.duplicate(id)).collect();
            // The copies went in above their originals; the gap moved up by
            // those below it.
            let list = doc.siblings(to.parent);
            index = (0..=list.len())
                .find(|&i| {
                    let old = list[..i].iter().filter(|id| !moving.contains(id));
                    old.count() == to.index
                })
                .unwrap_or(list.len());
        }
        doc.move_layers(&moving, to.parent, index);
        moving
    });
    if copy {
        tab.doc.active = placed.last().copied();
        tab.chosen = placed;
    }
}

/// Moves (or copies) a style, or one effect of it, to another layer.
pub(super) fn give_style(tab: &mut Tab, drag: StyleDrag, onto: LayerId, copy: bool) {
    let able = |id| {
        tab.doc
            .layer(id)
            .is_some_and(|l| !l.is_background() && crate::commands::can_style(l))
    };
    if drag.from == onto || !able(onto) {
        return;
    }
    let Some(from) = tab.doc.layer(drag.from).map(|l| l.props.effects.clone()) else {
        return;
    };
    let label = if copy {
        "Duplicate Layer Effects"
    } else {
        "Move Layer Effects"
    };
    tab.edit(label, |doc| {
        if let Some(l) = doc.layer_mut(onto) {
            match drag.effect {
                Some((kind, i)) => kind.copy(&from, i, &mut l.props.effects),
                None => l.props.effects = from.clone(),
            }
        }
        if !copy {
            take_style(doc, drag);
        }
    });
}

/// Removes what a style drag carries from its layer.
pub(super) fn take_style(doc: &mut photogon_core::Document, drag: StyleDrag) {
    if let Some(l) = doc.layer_mut(drag.from) {
        match drag.effect {
            Some((kind, i)) => kind.remove(&mut l.props.effects, i),
            None => l.props.effects = Default::default(),
        }
    }
}

/// Scrolls when something is held near the top or bottom of the list.
fn scroll(ui: &Ui, at: Pos2) {
    let list = ui.clip_rect();
    let near = 18.0f32.min(list.height() / 4.0);
    let push = if at.y < list.top() + near {
        6.0
    } else if at.y > list.bottom() - near {
        -6.0
    } else {
        return;
    };
    ui.scroll_with_delta(vec2(0.0, push));
    ui.ctx().request_repaint();
}

pub(super) fn on_list(app: &mut PhotogonApp, ui: &Ui, places: &[Place]) {
    let ctx = ui.ctx().clone();
    let Some(at) = ctx.input(|i| i.pointer.interact_pos()) else {
        return;
    };
    let here = ui.clip_rect().contains(at) && ctx.layer_id_at(at) == Some(ui.layer_id());
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    if !here || !DragAndDrop::has_any_payload(&ctx) {
        return;
    }
    let (released, copy) = ctx.input(|i| (i.pointer.any_released(), i.modifiers.alt));
    if let Some(drag) = DragAndDrop::payload::<LayerDrag>(&ctx) {
        scroll(ui, at);
        let Some(to) = spot(tab, places, at) else {
            return;
        };
        paint(ui, to.mark);
        if released {
            DragAndDrop::clear_payload(&ctx);
            let own = drag.from == tab.id && drag.pixels.is_none();
            if let (true, Some(frame), &[id]) = (own, to.frame, &drag.ids[..]) {
                tab.edit("Place in Frame", |doc| doc.layer_into_frame(id, frame));
                tab.chosen = vec![frame];
            } else if own {
                drop_layers(tab, &drag.ids, to, copy);
            } else {
                // From another document: copied in at this place.
                let place = Some((to.parent, to.index));
                let landing = Landing {
                    place,
                    ..Landing::default()
                };
                carry_over::bring(app, &drag, landing);
            }
        }
        return;
    }
    let mask = DragAndDrop::payload::<MaskDrag>(&ctx);
    let style = DragAndDrop::payload::<StyleDrag>(&ctx);
    let Some(place) = places.iter().find(|p| p.rect.contains(at)) else {
        return;
    };
    if mask.is_none() && style.is_none() {
        return;
    }
    scroll(ui, at);
    paint(ui, Mark::Into(place.rect));
    if !released {
        return;
    }
    DragAndDrop::clear_payload(&ctx);
    let onto = place.row.id;
    if let Some(style) = style {
        give_style(tab, *style, onto, copy);
    } else if let Some(mask) = mask {
        // A mask the layer already had is replaced.
        let label = if copy {
            "Duplicate Layer Mask"
        } else {
            "Move Layer Mask"
        };
        if tab.edit(label, |doc| move_mask(doc, mask.0, onto, copy)) {
            tab.doc.active = Some(onto);
            tab.paint_mask(onto);
        }
    }
}
