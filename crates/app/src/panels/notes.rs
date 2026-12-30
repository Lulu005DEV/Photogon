//! The Notes panel: the text of one note at a time, with buttons to go
//! through them.

use egui::{Ui, pos2};

use crate::app::PhotogonApp;
use crate::icons::{self, Icon};
use crate::tools::notes;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tab() else {
        ui.weak("No document");
        return;
    };
    let ids: Vec<u32> = tab.doc.extras.marks.notes.iter().map(|n| n.id).collect();
    if ids.is_empty() {
        ui.weak("No notes. Click the picture with the Note tool to leave one.");
        return;
    }
    let chosen = app.tools.marking.note;
    let at = chosen.and_then(|id| ids.iter().position(|&i| i == id));
    let at = at.unwrap_or_else(|| {
        // Always show one, so that the panel is never empty beside notes.
        app.tools.marking.note = Some(ids[0]);
        0
    });
    let label = ui.weak(format!("Note {} of {}", at + 1, ids.len()));
    let line = ui.text_style_height(&egui::TextStyle::Body).max(1.0);
    let rows = ((app.workspace.room - 70.0) / line).floor().max(3.0) as usize;
    let width = ui.available_width();
    notes::editor(app, ui, (rows, width), label.id);
    ui.horizontal(|ui| {
        let step = |by: usize| ids[(at + by) % ids.len()];
        let many = ids.len() > 1;
        ui.add_enabled_ui(many, |ui| {
            let back = icons::button(ui, Icon::Up, "Previous Note", false, 24.0);
            if back.clicked() {
                go(app, step(ids.len() - 1));
            }
            if icons::button(ui, Icon::Down, "Next Note", false, 24.0).clicked() {
                go(app, step(1));
            }
        });
        if icons::button(ui, Icon::Trash, "Delete Note", false, 24.0).clicked() {
            delete(app);
        }
    });
}

/// Chooses a note, and moves the view if the note is outside it.
fn go(app: &mut PhotogonApp, id: u32) {
    app.tools.marking.note = Some(id);
    app.tools.marking.draft = None;
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let spot = tab.doc.extras.marks.notes.iter().find(|n| n.id == id);
    if let Some(at) = spot.map(|n| pos2(n.at.0 as f32, n.at.1 as f32))
        && !tab.view.area.shrink(20.0).contains(tab.view.to_screen(at))
    {
        tab.view.center = at;
    }
}

/// Deletes the note on show.
pub fn delete(app: &mut PhotogonApp) {
    let Some(id) = app.tools.marking.note.take() else {
        return;
    };
    app.tools.marking.draft = None;
    if let Some(tab) = app.tab_mut() {
        tab.edit("Remove Note", |doc| {
            doc.extras.marks.notes.retain(|n| n.id != id)
        });
    }
}

pub fn delete_all(app: &mut PhotogonApp) {
    app.tools.marking.note = None;
    app.tools.marking.draft = None;
    if let Some(tab) = app.tab_mut() {
        tab.edit("Delete All Notes", |doc| doc.extras.marks.notes.clear());
    }
}
