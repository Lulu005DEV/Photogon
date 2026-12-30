//! Helpers for tests that work in one panel.

#![allow(dead_code, clippy::unwrap_used, clippy::panic)]

use egui::accesskit::Toggled;
use egui_kittest::kittest::{NodeT, Queryable};
use photogon::workspace::layout::{Column, Group, Layout, PanelId};

use super::{App, frames};

/// Leaves just this panel in the dock, with the whole height to itself.
pub fn only_panel(h: &mut App, id: PanelId) {
    only_panels(h, &[id]);
}

/// Leaves just these panels, sharing the height, one below the other.
pub fn only_panels(h: &mut App, ids: &[PanelId]) {
    let mut layout = Layout::empty();
    layout.right.push(Column {
        width: 320.0,
        groups: ids.iter().map(|&id| Group::new(&[id], 600.0)).collect(),
        ..Column::default()
    });
    h.state_mut().settings.layout = layout;
    h.state_mut().workspace.flyout = None;
    frames(h);
}

/// Opens a panel in a window of its own, big enough to show all of it.
pub fn float_panel(h: &mut App, id: PanelId, size: [f32; 2]) {
    let layout = &mut h.state_mut().settings.layout;
    layout.hide(id);
    layout.float(id, [120.0, 90.0]);
    if let Some(f) = layout.floats.last_mut() {
        f.size = size;
    }
    frames(h);
}

pub fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    frames(h);
}

/// Opens a panel's menu and chooses an entry.
pub fn panel_menu(h: &mut App, id: PanelId, entry: &str) {
    click(h, &format!("{} menu", id.tab()));
    // The panel may have a button of the same name; the menu is drawn last.
    h.get_all_by_label(entry).last().unwrap().click();
    frames(h);
}

/// Whether a menu entry has its tick.
pub fn ticked(h: &App, label: &str) -> bool {
    let states: Vec<_> = h
        .get_all_by_label(label)
        .filter_map(|n| n.accesskit_node().toggled())
        .collect();
    assert_eq!(states.len(), 1, "one entry called {label}");
    states[0] == Toggled::True
}
