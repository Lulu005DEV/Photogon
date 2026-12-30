//! The Artboard tool (in the V group): draws artboards, moves and resizes
//! them, and adds one beside another with the + buttons. The canvas follows.

use egui::{Pos2, Rect, Vec2, pos2};
use photogon_core::color::WHITE;
use photogon_core::doc::Side;
use photogon_core::{IRect, LayerId};

use super::board_parts::{PLUS, active_board, named_at, plus_buttons};
use super::box_drag::{BoxDrag, drawn, hold_at};
use super::frame_hits::as_rect;
use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::session::Tab;

/// What a drag of the Artboard tool is doing.
#[derive(Clone, Debug, Default)]
pub enum Boarding {
    #[default]
    Nothing,
    Draw {
        from: Pos2,
        now: Rect,
    },
    Carry {
        id: LayerId,
        moved: (i32, i32),
    },
    Resize {
        id: LayerId,
        hold: BoxDrag,
    },
}

/// A press of the Move tool on an artboard's name picks and carries it.
pub fn grab_name(app: &mut PhotogonApp, p: Pointer) -> bool {
    let Some(tab) = app.tab() else {
        return false;
    };
    match named_at(tab, tab.view, pos2(p.x, p.y)) {
        Some(id) => {
            carry(app, id);
            true
        }
        None => false,
    }
}

fn carry(app: &mut PhotogonApp, id: LayerId) {
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    tab.doc.active = Some(id);
    tab.chosen = vec![id];
    if tab.doc.layer(id).is_none_or(|l| l.locks().position) {
        app.notice("The artboard is locked. Unlock its position to move it.");
        return;
    }
    tab.finish_gesture();
    tab.begin_gesture("Move Artboard");
    app.tools.boarding = Boarding::Carry { id, moved: (0, 0) };
}

pub fn pointer(app: &mut PhotogonApp, view: View, p: Pointer) {
    if p.phase == Phase::Press {
        press(app, view, p);
    } else {
        follow(app, p);
    }
}

fn press(app: &mut PhotogonApp, view: View, p: Pointer) {
    let at = pos2(p.x, p.y);
    // The buttons are drawn while nothing is pressed.
    app.tools.pressed = false;
    let buttons = plus_buttons(app, view);
    app.tools.pressed = true;
    let on = view.to_screen(at);
    if let Some((side, _)) = buttons.into_iter().find(|b| b.1.distance(on) <= PLUS + 3.0) {
        app.tools.pressed = false;
        add_beside(app, side, p.alt);
        return;
    }
    let Some(tab) = app.tab() else {
        return;
    };
    let active = active_board(tab).and_then(|id| Some((id, tab.doc.artboard(id)?)));
    if let Some((id, board)) = active
        && let Some(hold) = hold_at(as_rect(board.rect()), at, 9.0 / view.scale())
    {
        let tab = &mut app.tabs[app.current];
        tab.finish_gesture();
        tab.begin_gesture("Resize Artboard");
        app.tools.boarding = Boarding::Resize { id, hold };
        return;
    }
    let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
    if let Some(id) = named_at(tab, view, at).or_else(|| tab.doc.artboard_at(x, y)) {
        carry(app, id);
        return;
    }
    app.tools.boarding = Boarding::Draw {
        from: at,
        now: Rect::from_min_max(at, at),
    };
}

/// The rest of a drag. True if there is one.
pub fn follow(app: &mut PhotogonApp, p: Pointer) -> bool {
    let at = pos2(p.x, p.y);
    let last = p.phase == Phase::Release;
    let anchor = app.tools.anchor;
    match app.tools.boarding.clone() {
        Boarding::Nothing => return false,
        Boarding::Draw { from, .. } => {
            let now = drawn(from, at, p.shift, p.alt);
            app.tools.boarding = Boarding::Draw { from, now };
            if last && now.width() >= 2.0 && now.height() >= 2.0 {
                add(app, whole(now));
            }
        }
        Boarding::Carry { id, moved } => {
            let by = (at - pos2(anchor.0, anchor.1)).round();
            let by = if p.shift && by.x.abs() > by.y.abs() {
                (by.x as i32, 0)
            } else if p.shift {
                (0, by.y as i32)
            } else {
                (by.x as i32, by.y as i32)
            };
            if let Some(tab) = app.tabs.get_mut(app.current) {
                tab.doc.translate_layer(id, by.0 - moved.0, by.1 - moved.1);
            }
            app.tools.boarding = Boarding::Carry { id, moved: by };
        }
        Boarding::Resize { id, hold } => {
            let next = whole(hold.to(at, p.shift, p.alt));
            if let Some(tab) = app.tabs.get_mut(app.current) {
                resize(tab, id, next);
            }
        }
    }
    if last {
        let done = std::mem::take(&mut app.tools.boarding);
        if !matches!(done, Boarding::Draw { .. })
            && let Some(tab) = app.tabs.get_mut(app.current)
        {
            tab.fit_artboards();
            tab.finish_gesture();
        }
    }
    true
}

/// Only the edges change, even where a drag leaves the size as it was.
fn resize(tab: &mut Tab, id: LayerId, to: IRect) {
    if let Some(b) = tab
        .doc
        .layer_mut(id)
        .and_then(|l| l.props.artboard.as_mut())
    {
        (b.x, b.y, b.w, b.h) = (to.x, to.y, to.w as u32, to.h as u32);
    }
}

fn whole(r: Rect) -> IRect {
    let long = |v: f32| (v.round() as i32).clamp(1, 30_000);
    IRect::new(
        r.left().round() as i32,
        r.top().round() as i32,
        long(r.width()),
        long(r.height()),
    )
}

/// Adds an artboard at `rect` and picks it.
pub fn add(app: &mut PhotogonApp, rect: IRect) {
    if let Some(tab) = app.tab_mut() {
        tab.begin_gesture("New Artboard");
        let id = tab.doc.add_artboard(rect, Some(WHITE));
        chosen(tab, id);
    }
}

fn add_beside(app: &mut PhotogonApp, side: Side, copy: bool) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let Some(from) = active_board(tab) else {
        return;
    };
    tab.begin_gesture(if copy {
        "Duplicate Artboard"
    } else {
        "New Artboard"
    });
    if let Some(id) = tab.doc.artboard_beside(from, side, copy) {
        chosen(tab, id);
    }
    tab.finish_gesture();
}

fn chosen(tab: &mut Tab, id: LayerId) {
    tab.fit_artboards();
    tab.finish_gesture();
    tab.doc.active = Some(id);
    tab.chosen = vec![id];
}

impl Tab {
    /// Makes the canvas hold every artboard. What is on screen stays where
    /// it is, though the canvas may have grown to the left or upward.
    pub fn fit_artboards(&mut self) {
        let (dx, dy) = self.doc.fit_canvas_to_artboards();
        self.view.center += Vec2::new(dx as f32, dy as f32);
    }
}
