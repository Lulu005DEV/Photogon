//! The Move tool and nudging layers or selected pixels.

use egui::{Pos2, pos2};
use photogon_core::paint::can_paint;
use photogon_core::{Document, LayerId, LayerKind};

use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::session::Tab;

/// What the current drag is moving.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// The selected layers and any linked to them.
    #[default]
    Layers,
    /// The selected pixels of one layer. `copy` keeps the originals (Alt).
    Pixels { id: LayerId, copy: bool },
}

/// The visible layers with a pixel at the point, top first.
pub fn layers_at(doc: &Document, at: Pos2) -> Vec<LayerId> {
    let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
    doc.all_rows()
        .iter()
        .filter_map(|r| doc.layer(r.id))
        .filter(|l| !l.is_group() && doc.is_shown(l.id))
        .filter(|l| {
            let (ox, oy) = l.props.offset;
            l.pixels.get(x - ox, y - oy)[3] > 0.0
        })
        .map(|l| l.id)
        .collect()
}

/// The text layer a double-click at the point means: the uppermost layer
/// there, anywhere in the box around its letters.
fn text_at(doc: &Document, at: Pos2) -> Option<LayerId> {
    let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
    let above = layers_at(doc, at);
    for row in doc.all_rows() {
        let layer = doc.layer(row.id)?;
        if matches!(layer.props.kind, LayerKind::Text(_))
            && doc.is_shown(row.id)
            && layer.pixel_bounds().contains(x, y)
        {
            return Some(row.id);
        }
        if above.contains(&row.id) {
            return None;
        }
    }
    None
}

/// The layers a move would shift: picked and linked ones that are not locked.
fn movable(tab: &Tab) -> Vec<LayerId> {
    let mut ids = tab.linked_targets();
    ids.retain(|&id| tab.doc.layer(id).is_some_and(|l| !l.locks().position));
    ids
}

/// The layer whose selected pixels the Move tool moves, if any.
fn pixels_to_move(tab: &Tab) -> Option<LayerId> {
    tab.doc.selection.as_ref()?;
    tab.doc.active.filter(|&id| can_paint(&tab.doc, id))
}

/// What a press picks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Auto {
    Off,
    Layer,
    Group,
}

/// The layer itself, or the outermost group it is in (on its artboard).
fn around(doc: &Document, hit: LayerId, auto: Auto) -> LayerId {
    let mut at = hit;
    while auto == Auto::Group
        && let Some(parent) = doc.parent_of(at)
        && doc
            .layer(parent)
            .is_some_and(|l| l.props.artboard.is_none())
    {
        at = parent;
    }
    at
}

/// Starts a drag: picks the layer under the pointer, or lifts pixels, or
/// duplicates the layers when Alt is held.
fn press(tab: &mut Tab, p: Pointer, auto: Auto) -> Mode {
    tab.finish_gesture();
    tab.begin_gesture("Move");
    if let Some(id) = pixels_to_move(tab) {
        tab.floats.dragging = super::floating::take(tab, id, p.alt);
        return Mode::Pixels { id, copy: p.alt };
    }
    if auto != Auto::Off
        && let Some(&hit) = layers_at(&tab.doc, pos2(p.x, p.y)).first()
        && let hit = around(&tab.doc, hit, auto)
        && !tab.targets().contains(&hit)
    {
        tab.doc.active = Some(hit);
        tab.chosen = vec![hit];
    }
    if p.alt {
        let copies: Vec<LayerId> = tab
            .linked_targets()
            .iter()
            .filter_map(|&id| tab.doc.duplicate(id))
            .collect();
        if let Some(&last) = copies.last() {
            tab.chosen = copies;
            tab.doc.active = Some(last);
        }
    }
    Mode::Layers
}

/// `temporary` is a Ctrl-drag with another tool: Move with auto-select on.
pub fn pointer(app: &mut PhotogonApp, p: Pointer, temporary: bool) {
    if p.phase == Phase::Press && p.double && !temporary {
        let text = app.tab().and_then(|t| text_at(&t.doc, pos2(p.x, p.y)));
        if let Some(id) = text {
            super::text::edit_text_layer(app, id);
            // The button is still down; its release is not a click on the text.
            app.tools.pressed = true;
            return;
        }
    }
    let o = &app.tools.options;
    let auto = match (temporary || o.move_auto_select != p.ctrl, o.move_auto_group) {
        (false, _) => Auto::Off,
        (true, false) => Auto::Layer,
        (true, true) => Auto::Group,
    };
    if p.phase == Phase::Press {
        let held =
            super::boarding::grab_name(app, p) || super::framing::grab(app, p, auto != Auto::Off);
        if held {
            return;
        }
    } else if super::framing::follow(app, p) || super::boarding::follow(app, p) {
        return;
    }
    let anchor = app.tools.anchor;
    let scale = app.tab().map(|t| t.view.scale());
    if p.phase == Phase::Press {
        let Some(tab) = app.tabs.get_mut(app.current) else {
            return;
        };
        app.tools.move_mode = press(tab, p, auto);
        app.tools.moved = (0, 0);
        let carried = movable(tab);
        if app.tools.move_mode == Mode::Layers && carried.is_empty() {
            let background = tab.doc.active.is_some_and(|id| tab.doc.is_background(id));
            app.status = if background {
                "The Background layer is locked. Double-click it in the Layers panel to make it an ordinary layer.".into()
            } else {
                "The layer is locked. Unlock its position to move it.".into()
            };
        }
        super::move_snap::begin(app, app.tools.move_mode, &carried);
        return;
    }
    let mut dx = (p.x - anchor.0).round() as i32;
    let mut dy = (p.y - anchor.1).round() as i32;
    // Shift keeps the movement on one axis.
    let mut free = (true, true);
    if p.shift {
        if dx.abs() > dy.abs() {
            (dy, free.1) = (0, false);
        } else {
            (dx, free.0) = (0, false);
        }
    }
    // Edges and middles line up with guides, the grid and other layers.
    if let Some(scale) = scale {
        (dx, dy) = super::move_snap::adjust(app, scale, (dx, dy), free);
    }
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let (mx, my) = app.tools.moved;
    if (dx, dy) != (mx, my) {
        match app.tools.move_mode {
            Mode::Pixels { .. } => {
                let float = tab.floats.dragging.as_ref();
                let moved = float
                    .zip(tab.gesture_start())
                    .and_then(|(float, base)| float.placed(base, (dx, dy)));
                if let Some(doc) = moved {
                    tab.doc = doc;
                }
            }
            Mode::Layers => {
                let ids = movable(tab);
                for &id in &ids {
                    tab.doc.translate_layer(id, dx - mx, dy - my);
                }
                let boards = !tab.doc.artboards().is_empty();
                if let Some(base) = tab.gesture_start().filter(|_| boards).cloned() {
                    tab.doc.carry_over_artboards(&ids, &base);
                }
            }
        }
        app.tools.moved = (dx, dy);
    }
    if p.phase == Phase::Release {
        if app.tools.move_mode == Mode::Layers && (dx, dy) != (0, 0) {
            tab.fit_artboards();
        }
        tab.finish_gesture();
        // The pixels stay floating where they were dropped.
        if let Some(float) = tab.floats.dragging.take()
            && (dx, dy) != (0, 0)
        {
            super::floating::keep(tab, float.moved((dx, dy)));
        }
        app.workspace.snap.clear();
        app.workspace.snap.moving = None;
    }
}

/// Arrow keys: the selected pixels if there is a selection, else the layers.
pub fn nudge(app: &mut PhotogonApp, dx: i32, dy: i32) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    if let Some(id) = pixels_to_move(tab) {
        tab.finish_gesture();
        super::floating::nudge(tab, id, (dx, dy));
        return;
    }
    let ids = movable(tab);
    tab.edit("Nudge", |doc| {
        ids.iter().for_each(|&id| doc.translate_layer(id, dx, dy));
    });
}
