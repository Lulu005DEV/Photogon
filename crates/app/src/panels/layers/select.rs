//! Picking layers in the panel: plain click, Ctrl-click and Shift-click.

use egui::Modifiers;
use photogon_core::LayerId;
use photogon_core::doc::Row;

use crate::session::Tab;

/// Applies a click on a layer's name, given the keys held at the time.
pub fn click(tab: &mut Tab, rows: &[Row], id: LayerId, held: Modifiers) {
    // The row stands for all of a frame; its pictures pick a part.
    tab.part_of = None;
    if held.shift {
        shift_click(tab, rows, id);
    } else if held.command {
        ctrl_click(tab, id);
    } else {
        tab.chosen = vec![id];
        tab.doc.active = Some(id);
    }
}

/// Everything between the active layer and the one clicked, as listed. The
/// active layer stays the anchor, so a second Shift-click re-sizes the range.
fn shift_click(tab: &mut Tab, rows: &[Row], id: LayerId) {
    let Some(anchor) = tab.doc.active else {
        tab.doc.active = Some(id);
        tab.chosen = vec![id];
        return;
    };
    let position = |wanted: LayerId| rows.iter().position(|r| r.id == wanted);
    let (Some(a), Some(b)) = (position(anchor), position(id)) else {
        return;
    };
    let (from, to) = (a.min(b), a.max(b));
    tab.chosen = rows[from..=to].iter().map(|r| r.id).collect();
}

/// Adds the layer to the picked ones, or takes it out if it is already there.
fn ctrl_click(tab: &mut Tab, id: LayerId) {
    let mut picked = tab.targets();
    if let Some(at) = picked.iter().position(|&p| p == id) {
        // The last layer can't be un-picked: something always stays selected.
        if picked.len() > 1 {
            picked.remove(at);
        }
    } else {
        picked.push(id);
    }
    let active = if picked.contains(&id) {
        id
    } else {
        picked.last().copied().unwrap_or(id)
    };
    tab.chosen = picked;
    tab.doc.active = Some(active);
}
