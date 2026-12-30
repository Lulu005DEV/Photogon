//! The dock: columns of tab groups at the sides of the window, columns folded
//! to icons, and groups that float. Where everything is comes from
//! `workspace::layout`; this draws it and turns the mouse into changes to it.

mod column;
mod contents;
mod drag;
mod float;
mod foot;
mod group;
mod icons;
mod menu;
mod tab_fit;
mod tab_row;

pub use drag::finish as finish_drag;
pub use foot::to_the_right;

use egui::{Context, Frame, Id, Panel, Ui};

use super::reveal;
use crate::app::PhotogonApp;
use crate::workspace::layout::{PanelId, Side};

/// The room a window always keeps for the picture, in points.
const PICTURE: f32 = 160.0;

/// Every column on one side, the one at the window's edge first.
pub fn side(app: &mut PhotogonApp, ui: &mut Ui, side: Side) {
    for index in 0..app.settings.layout.columns(side).len() {
        let Some(c) = app.settings.layout.columns(side).get(index) else {
            break;
        };
        let width = if c.icons { c.icon_width } else { c.width };
        let width = width.min((ui.available_width() - PICTURE).max(36.0));
        let id = Id::NULL.with(("dock", side, index));
        let panel = match side {
            Side::Left => Panel::left(id),
            Side::Right => Panel::right(id),
        };
        panel
            .exact_size(width)
            .resizable(false)
            .frame(Frame::NONE.fill(crate::theme::strip()))
            .show(ui, |ui| column::show(app, ui, side, index));
    }
}

/// What lies over the picture: the panel opened from an icon, and the groups
/// in windows of their own.
pub fn floating(app: &mut PhotogonApp, ctx: &Context) {
    icons::flyout(app, ctx);
    float::show(app, ctx);
}

/// Opens the panel a command asked for.
pub fn reveal_requested(app: &mut PhotogonApp, ctx: &Context) {
    if let Some(id) = reveal::take(ctx).and_then(|t| PanelId::from_title(&t)) {
        app.open_panel(id);
    }
}
