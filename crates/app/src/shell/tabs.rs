//! Document tabs: click to switch, drag to reorder, right-click for a menu.

use egui::{Rect, ScrollArea, Sense, Stroke, Ui, pos2};
use photogon_core::depth::Depth;

use crate::app::PhotogonApp;
use crate::icons::{self, Icon};
use crate::session::Tab;
use crate::theme;
use crate::workspace::carry_over;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    ScrollArea::horizontal().show(ui, |ui| {
        ui.horizontal_centered(|ui| {
            quiet(ui);
            let mut close = None;
            let mut switch = None;
            let mut dragging = None;
            let mut rects: Vec<Rect> = Vec::new();
            for index in 0..app.tabs.len() {
                let tab = &app.tabs[index];
                let title = title(tab);
                let tip = format!("Close {}", tab.name);
                let id = tab.id;
                let tab_response = ui
                    .selectable_label(index == app.current, title)
                    .interact(Sense::click_and_drag());
                rects.push(tab_response.rect);
                let seen = tab_response.rect.intersect(ui.clip_rect());
                app.workspace.geometry.tabs.push((id, seen));
                if tab_response.clicked() || tab_response.secondary_clicked() {
                    switch = Some(index);
                }
                if tab_response.dragged() {
                    dragging = Some(index);
                }
                if tab_response.dragged() && pulled_out(ui, tab_response.rect) {
                    hint(ui);
                }
                if tab_response.drag_stopped() {
                    let at = ui.input(|i| i.pointer.latest_pos());
                    if pulled_out(ui, tab_response.rect) {
                        // Pulled well away from the strip: its own window.
                        app.switch_to(index);
                        app.detach_tab(index);
                    } else if let Some(to) = at.and_then(|p| target(&rects, p.x)) {
                        app.move_tab(index, to);
                    }
                }
                tab_response.context_menu(|ui| crate::menus::tab_menu(app, ui, index));
                if icons::button(ui, Icon::Close, &tip, false, 18.0).clicked() {
                    close = Some(index);
                }
                ui.add_space(4.0);
            }
            if let (Some(from), Some(at)) = (dragging, ui.input(|i| i.pointer.latest_pos())) {
                indicator(ui, &rects, from, at.x);
            }
            carry_over::over_tabs(app, ui.ctx());
            if let Some(index) = switch.filter(|&i| i != app.current) {
                app.switch_to(index);
            }
            if let Some(index) = close {
                app.request_close(index);
            }
        });
    });
}

/// The tab in front is lighter than the others, not in the highlight color:
/// what is chosen in the picture should stand out more than its name.
fn quiet(ui: &mut Ui) {
    let v = ui.visuals_mut();
    v.selection.bg_fill = theme::raised();
    v.selection.stroke.color = theme::text_strong();
    v.widgets.inactive.fg_stroke.color = theme::text_dim();
    v.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
}

/// "test.png @ 100% (Layer 1, RGB/8)", with an asterisk while there are
/// unsaved changes.
fn title(tab: &Tab) -> String {
    let bits = match tab.doc.depth {
        Depth::Eight => 8,
        Depth::Sixteen => 16,
        Depth::Float => 32,
    };
    let zoom = tab.view.zoom * 100.0;
    let zoom = if zoom < 10.0 && zoom.fract() > 0.05 {
        format!("{zoom:.1}")
    } else {
        format!("{zoom:.0}")
    };
    if let Some(channel) = &tab.channel_edit {
        let mark = if tab.modified() { " *" } else { "" };
        return format!("{} @ {zoom}% ({}/8){mark}", tab.name, channel.name);
    }
    let kind = if tab.mask_target().is_some() && tab.mask_of == tab.doc.active {
        "Layer Mask"
    } else {
        tab.doc.info.mode.short()
    };
    let inside = match tab.doc.active_layer() {
        // The Background is the only layer of most pictures and goes unsaid.
        Some(layer) if !layer.is_background() || tab.doc.layer_count() > 1 => {
            format!("{}, {kind}/{bits}", layer.props.name)
        }
        _ => format!("{kind}/{bits}"),
    };
    let mark = if tab.modified() { " *" } else { "" };
    let own = if tab.detached { " (own window)" } else { "" };
    format!("{} @ {zoom}% ({inside}){mark}{own}", tab.name)
}

/// True when the pointer has been taken well above or below the tab strip.
fn pulled_out(ui: &Ui, tab: Rect) -> bool {
    ui.input(|i| i.pointer.latest_pos())
        .is_some_and(|p| p.y > tab.bottom() + PULL || p.y < tab.top() - PULL)
}

/// How far from the strip a tab must be dragged to leave it, in points.
const PULL: f32 = 40.0;

fn hint(ui: &Ui) {
    let Some(at) = ui.input(|i| i.pointer.latest_pos()) else {
        return;
    };
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::NULL.with("tab-pull"));
    ui.ctx().layer_painter(layer).text(
        at + egui::vec2(14.0, 14.0),
        egui::Align2::LEFT_TOP,
        "Release to open in its own window",
        egui::FontId::proportional(12.0),
        theme::accent(),
    );
}

/// The tab under horizontal position `x`. Past the last tab means the last.
fn target(rects: &[Rect], x: f32) -> Option<usize> {
    let hit = rects.iter().position(|r| x >= r.left() && x <= r.right());
    hit.or_else(|| (x > rects.last()?.right()).then(|| rects.len() - 1))
        .or_else(|| (x < rects.first()?.left()).then_some(0))
}

/// A bar where the dragged tab would land.
fn indicator(ui: &Ui, rects: &[Rect], from: usize, x: f32) {
    let Some(to) = target(rects, x) else {
        return;
    };
    let Some(rect) = rects.get(to) else {
        return;
    };
    let edge = if to >= from {
        rect.right()
    } else {
        rect.left()
    };
    let line = [pos2(edge, rect.top()), pos2(edge, rect.bottom())];
    ui.painter()
        .line_segment(line, Stroke::new(2.0, theme::accent()));
}
