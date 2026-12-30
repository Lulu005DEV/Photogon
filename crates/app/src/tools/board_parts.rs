//! The sizes artboards come in, and where their names and + buttons are.

use egui::{Pos2, Rect, vec2};
use photogon_core::doc::Side;
use photogon_core::{IRect, LayerId};

use super::Tool;
use super::box_drag::hold_at;
use super::frame_hits::as_rect;
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::session::Tab;

/// The size of the next artboard, in the options bar.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BoardSize {
    pub w: u32,
    pub h: u32,
}

impl Default for BoardSize {
    fn default() -> Self {
        Self { w: 1080, h: 1920 }
    }
}

/// Sizes to choose from.
pub const SIZES: &[(&str, u32, u32)] = &[
    ("Phone", 1080, 1920),
    ("Phone, tall", 1170, 2532),
    ("Phone, large", 1290, 2796),
    ("Tablet", 1640, 2360),
    ("Tablet, large", 2048, 2732),
    ("Laptop", 1440, 900),
    ("Desktop", 1920, 1080),
    ("Web page", 1366, 768),
    ("Square post", 1080, 1080),
    ("Tall post", 1080, 1350),
    ("Watch", 396, 484),
    ("App icon", 1024, 1024),
    ("A4 at 300 px/in", 2480, 3508),
    ("Letter at 300 px/in", 2550, 3300),
];

/// The artboard the active layer is, or is in.
pub fn active_board(tab: &Tab) -> Option<LayerId> {
    let mut at = tab.doc.active?;
    loop {
        if tab.doc.artboard(at).is_some() {
            return Some(at);
        }
        at = tab.doc.parent_of(at)?;
    }
}

/// How far outside the artboard its + buttons are, and their size, in points.
const AWAY: f32 = 22.0;
pub(super) const PLUS: f32 = 9.0;

pub fn on_screen(view: View, r: Rect) -> Rect {
    Rect::from_two_pos(view.to_screen(r.min), view.to_screen(r.max))
}

/// Where the + buttons of the active artboard are on screen.
pub fn plus_buttons(app: &PhotogonApp, view: View) -> Vec<(Side, Pos2)> {
    if app.tools.current != Tool::Artboard || app.tools.pressed {
        return Vec::new();
    }
    let board = app.tab().and_then(|t| t.doc.artboard(active_board(t)?));
    let Some(r) = board.map(|b| on_screen(view, as_rect(b.rect()))) else {
        return Vec::new();
    };
    let place = |side| match side {
        Side::Left => r.left_center() - vec2(AWAY, 0.0),
        Side::Right => r.right_center() + vec2(AWAY, 0.0),
        Side::Above => r.center_top() - vec2(0.0, AWAY),
        Side::Below => r.center_bottom() + vec2(0.0, AWAY),
    };
    Side::ALL.map(|s| (s, place(s))).to_vec()
}

/// Where the name of an artboard is written, on screen.
pub fn name_box(view: View, board: IRect, name: &str) -> Rect {
    let r = on_screen(view, as_rect(board));
    let wide = (name.chars().count() as f32 * 6.5 + 8.0).min(r.width().max(40.0));
    Rect::from_min_size(r.left_top() - vec2(0.0, 18.0), vec2(wide, 16.0))
}

/// The artboard whose name is at the point of the canvas.
pub(super) fn named_at(tab: &Tab, view: View, at: Pos2) -> Option<LayerId> {
    let at = view.to_screen(at);
    let boards = tab.doc.artboards().into_iter().rev();
    let mut hit = boards.filter(|&id| {
        let layer = tab.doc.layer(id);
        let place =
            layer.and_then(|l| Some(name_box(view, l.props.artboard?.rect(), &l.props.name)));
        place.is_some_and(|r| r.contains(at))
    });
    hit.next()
}

/// The pointer over artboards: what a press would take hold of.
pub fn cursor(app: &PhotogonApp, view: View, at: Pos2) -> egui::CursorIcon {
    use egui::CursorIcon as I;
    let Some(tab) = app.tab() else {
        return I::Crosshair;
    };
    let on = view.to_screen(at);
    if plus_buttons(app, view)
        .iter()
        .any(|b| b.1.distance(on) <= PLUS + 3.0)
    {
        return I::PointingHand;
    }
    let active = active_board(tab).and_then(|id| tab.doc.artboard(id));
    let hold = active.and_then(|b| hold_at(as_rect(b.rect()), at, 9.0 / view.scale()));
    if let Some(hold) = hold {
        return hold.cursor();
    }
    let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
    if named_at(tab, view, at).is_some() || tab.doc.artboard_at(x, y).is_some() {
        return I::Move;
    }
    I::Crosshair
}
