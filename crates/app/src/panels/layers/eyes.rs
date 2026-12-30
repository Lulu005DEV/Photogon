//! The column of eyes: click, drag down it, and Alt-click to see one layer.

use egui::{Rect, Sense, Ui, vec2};
use photogon_core::LayerId;

use super::info::Info;
use super::row::{EYES, Place};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};
use crate::session::{Solo, Tab};
use crate::theme;

/// A drag down the column in progress.
pub(super) struct Sweep {
    on: bool,
    last: f32,
}

/// The eye of one row.
pub(super) fn eye(app: &mut PhotogonApp, ui: &mut Ui, row: Rect, id: LayerId, info: &Info) {
    let cell = Rect::from_min_size(row.min, vec2(EYES, row.height()));
    let response = ui.interact(
        cell,
        ui.scope_id().with(("eye", id.0)),
        Sense::click_and_drag(),
    );
    let tip = if info.visible {
        format!("Hide {}", info.name)
    } else {
        format!("Show {}", info.name)
    };
    let on = info.visible;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &tip));
    let icon = Rect::from_center_size(cell.center(), vec2(17.0, 17.0));
    let (picture, color) = match (on, response.hovered()) {
        (true, true) => (Icon::Eye, theme::accent()),
        (true, false) => (Icon::Eye, theme::text()),
        (false, true) => (Icon::EyeOff, theme::text_dim()),
        (false, false) => (Icon::EyeOff, theme::text_dim().gamma_multiply(0.45)),
    };
    icons::paint(ui.painter(), icon, picture, color);
    let held = ui.input(|i| i.modifiers);
    if response.clicked() && held.alt {
        solo(app, id);
    } else if response.clicked()
        && let Some(tab) = app.tab_mut()
    {
        tab.edit("Layer Visibility", |doc| set(doc, id, !on));
    }
    if response.drag_started()
        && let Some(tab) = app.tabs.get_mut(app.current)
    {
        tab.finish_gesture();
        tab.begin_gesture("Layer Visibility");
        set(&mut tab.doc, id, !on);
        app.layer_panel.eyes = Some(Sweep {
            on: !on,
            last: cell.center().y,
        });
    }
    response.context_menu(|ui| menu(app, ui, id, on));
    response.on_hover_text(crate::settings::keys(&format!(
        "{tip}\nAlt-click shows only this layer"
    )));
}

fn set(doc: &mut photogon_core::Document, id: LayerId, on: bool) {
    if let Some(l) = doc.layer_mut(id) {
        l.props.visible = on;
    }
}

fn menu(app: &mut PhotogonApp, ui: &mut Ui, id: LayerId, on: bool) {
    let name = if on {
        "Hide This Layer"
    } else {
        "Show This Layer"
    };
    if ui.button(name).clicked() {
        if let Some(tab) = app.tab_mut() {
            tab.edit("Layer Visibility", |doc| set(doc, id, !on));
        }
        ui.close();
    }
    if ui.button("Show/Hide All Other Layers").clicked() {
        solo(app, id);
        ui.close();
    }
}

fn visibility(tab: &Tab) -> Vec<(LayerId, bool)> {
    tab.doc.layers().map(|l| (l.id, l.props.visible)).collect()
}

/// Shows only this layer. Doing it again brings the others back, as long as
/// nothing else was shown or hidden in between.
pub fn solo(app: &mut PhotogonApp, id: LayerId) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let last = tab.solo.take();
    if let Some(last) = last.filter(|s| s.layer == id && s.after == visibility(tab)) {
        tab.edit("Layer Visibility", |doc| {
            doc.restore_visibility(&last.before)
        });
        return;
    }
    let before = tab.edit("Layer Visibility", |doc| doc.show_only(id));
    tab.solo = Some(Solo {
        layer: id,
        before,
        after: visibility(tab),
    });
}

/// Carries a drag down the column on to every row it has passed.
pub(super) fn sweep(app: &mut PhotogonApp, ui: &Ui, places: &[Place]) {
    let Some(sweep) = &mut app.layer_panel.eyes else {
        return;
    };
    let Some(tab) = app.tabs.get_mut(app.current) else {
        app.layer_panel.eyes = None;
        return;
    };
    if let Some(at) = ui.input(|i| i.pointer.interact_pos()) {
        let (from, to) = (sweep.last.min(at.y), sweep.last.max(at.y));
        for place in places {
            if place.rect.top() < to && place.rect.bottom() > from {
                set(&mut tab.doc, place.row.id, sweep.on);
            }
        }
        sweep.last = at.y;
    }
    if !ui.input(|i| i.pointer.any_down()) {
        tab.finish_gesture();
        app.layer_panel.eyes = None;
    }
}
