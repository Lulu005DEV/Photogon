//! What is in a panel, below its tabs: it scrolls, and its row of buttons
//! stays at its foot.

use egui::{Rect, ScrollArea, Ui, UiBuilder, vec2};

use super::foot;
use crate::app::PhotogonApp;
use crate::panels::{body, locked};
use crate::workspace::layout::PanelId;

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, id: PanelId, rect: Rect) {
    let mut inner = rect.shrink2(vec2(8.0, 0.0));
    let mut rect = rect;
    let live = !locked(app, id);
    let buttons = foot::place(app, id, inner);
    if let Some(foot) = buttons {
        (inner.max.y, rect.max.y) = (foot.top(), foot.top());
    }
    let builder = UiBuilder::new()
        .id_salt(("panel-body", id))
        .max_rect(inner)
        .layout(egui::Layout::top_down(egui::Align::Min));
    // A child of its own, so that contents wider than the group are cut off
    // instead of pushing the column wider.
    let mut child = ui.new_child(builder);
    child.shrink_clip_rect(rect);
    ScrollArea::vertical()
        .id_salt(("panel", id))
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.add_space(6.0);
            app.workspace.room = inner.height() - 14.0;
            ui.add_enabled_ui(live, |ui| body(app, ui, id));
            ui.add_space(6.0);
        });
    if let Some(foot) = buttons {
        foot::show(app, ui, id, foot, live);
    }
}
