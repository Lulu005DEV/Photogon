//! Note: click to leave a note on the picture. Notes are saved in the
//! project; the text is typed in the options bar.

use egui::{Id, TextEdit, Ui};

use super::marking::{Grab, centres, inside, nearest, reach};
use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

pub fn pointer(app: &mut PhotogonApp, view: View, p: Pointer) {
    let (near_in, grab) = (reach(view), app.tools.marking.grab);
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let at = (p.x.floor() as i32, p.y.floor() as i32);
    let spots: Vec<(i32, i32)> = tab.doc.extras.marks.notes.iter().map(|n| n.at).collect();
    let near =
        nearest(&centres(&spots), (p.x, p.y), near_in).map(|i| tab.doc.extras.marks.notes[i].id);
    match (p.phase, near) {
        (Phase::Press, Some(id)) if p.alt => {
            tab.edit("Remove Note", |doc| {
                doc.extras.marks.notes.retain(|n| n.id != id)
            });
            app.tools.marking.note = None;
        }
        (Phase::Press, Some(id)) => {
            app.tools.marking.note = Some(id);
            app.tools.marking.grab = Some(Grab::Note(id));
        }
        (Phase::Press, None) if inside(tab, at) => {
            let id = tab.edit("Note", |doc| doc.extras.marks.add_note(at));
            app.tools.marking.note = Some(id);
        }
        (Phase::Drag | Phase::Release, _) => {
            if let Some(Grab::Note(id)) = grab {
                let to = (
                    at.0.clamp(0, tab.doc.width as i32 - 1),
                    at.1.clamp(0, tab.doc.height as i32 - 1),
                );
                let moved = tab
                    .doc
                    .extras
                    .marks
                    .notes
                    .iter()
                    .any(|n| n.id == id && n.at != to);
                if moved {
                    tab.begin_gesture("Move Note");
                    if let Some(n) = tab.doc.extras.marks.notes.iter_mut().find(|n| n.id == id) {
                        n.at = to;
                    }
                }
            }
        }
        _ => {}
    }
    if p.phase == Phase::Release {
        app.tools.marking.cancel();
        if let Some(tab) = app.tab_mut() {
            tab.finish_gesture();
        }
    }
}

/// The text box for the chosen note, in the options bar and in the Notes
/// panel. Typing becomes one undo step when the box is left. Nothing is drawn
/// and `None` comes back if no note is chosen.
pub fn editor(app: &mut PhotogonApp, ui: &mut Ui, size: (usize, f32), label: Id) -> Option<u32> {
    let chosen = app.tools.marking.note;
    let notes = app.tab().map(|t| &t.doc.extras.marks.notes)?;
    let note = notes.iter().find(|n| Some(n.id) == chosen).cloned()?;
    let mut text = match &app.tools.marking.draft {
        Some((id, t)) if *id == note.id => t.clone(),
        _ => note.text.clone(),
    };
    let field = TextEdit::multiline(&mut text)
        .id_salt(("note", note.id))
        .desired_rows(size.0)
        .desired_width(size.1);
    let edit = ui.add(field).labelled_by(label);
    if edit.has_focus() || edit.changed() {
        app.tools.marking.draft = Some((note.id, text.clone()));
    }
    if edit.lost_focus() {
        app.tools.marking.draft = None;
        if text != note.text
            && let Some(tab) = app.tab_mut()
        {
            tab.edit("Edit Note", |doc| {
                let notes = &mut doc.extras.marks.notes;
                if let Some(n) = notes.iter_mut().find(|n| n.id == note.id) {
                    n.text = text;
                }
            });
        }
    }
    Some(note.id)
}

/// The bar: the text of the chosen note, and a way to delete it.
pub fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let marks = app.tab().map(|t| &t.doc.extras.marks.notes);
    let chosen = app.tools.marking.note;
    if !marks.is_some_and(|m| m.iter().any(|n| Some(n.id) == chosen)) {
        crate::widgets::hint(
            ui,
            "Click to leave a note. Click a note to edit it, drag to move it, Alt-click to remove it.",
        );
        return;
    }
    let label = ui.label("Note text");
    editor(app, ui, (1, 280.0), label.id);
    if ui.button("Delete note").clicked() {
        crate::panels::notes::delete(app);
    }
    let panel = crate::workspace::layout::PanelId::Notes;
    if !app.panel_visible(panel) && ui.button("Open Notes Panel").clicked() {
        app.open_panel(panel);
    }
}
