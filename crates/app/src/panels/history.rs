//! The list of undo steps. Click one to go to that point. Snapshots keep a
//! named copy of the document that can be restored as one more undo step.

use egui::{CollapsingHeader, RichText, ScrollArea, Ui};

use super::fill::Fill;
use crate::app::PhotogonApp;

enum Action {
    Jump(usize),
    NewSnapshot,
    Restore(usize),
    Delete(usize),
    CopyName(String),
    Source(usize),
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tab() else {
        ui.weak("No document");
        return;
    };
    let mut action = None;
    let fill = Fill::start(ui, "history-fill", app.workspace.room);
    CollapsingHeader::new("Snapshots")
        .default_open(true)
        .show(ui, |ui| snapshots(tab, ui, &mut action));
    ui.separator();
    steps(tab, ui, fill.list, &mut action);
    fill.finish(ui);
    match action {
        Some(Action::Jump(step)) => {
            if let Some(tab) = app.tab_mut() {
                tab.finish_gesture();
                tab.travel(|history, doc| history.jump(doc, step));
            }
        }
        Some(Action::NewSnapshot) => app.take_snapshot(),
        Some(Action::Restore(i)) => {
            if let Some(tab) = app.tab_mut() {
                tab.restore_snapshot(i);
            }
        }
        Some(Action::Delete(i)) => {
            if let Some(tab) = app.tab_mut() {
                tab.delete_snapshot(i);
            }
        }
        Some(Action::CopyName(name)) => ui.ctx().copy_text(name),
        Some(Action::Source(step)) => {
            if let Some(tab) = app.tab_mut() {
                tab.use_step_as_source(step);
            }
        }
        None => {}
    }
}

fn snapshots(tab: &crate::session::Tab, ui: &mut Ui, action: &mut Option<Action>) {
    if ui
        .button("New snapshot")
        .on_hover_text("Keep the document as it is now. Snapshots last until the tab is closed.")
        .clicked()
    {
        *action = Some(Action::NewSnapshot);
    }
    for (i, snapshot) in tab.snapshots.iter().enumerate() {
        ui.horizontal(|ui| {
            let row = ui.selectable_label(false, &snapshot.name);
            if row
                .on_hover_text("Click to restore (one undo step)")
                .clicked()
            {
                *action = Some(Action::Restore(i));
            }
            if ui
                .small_button("×")
                .on_hover_text("Delete snapshot")
                .clicked()
            {
                *action = Some(Action::Delete(i));
            }
        });
    }
}

fn steps(tab: &crate::session::Tab, ui: &mut Ui, height: f32, action: &mut Option<Action>) {
    let applied = tab.history.applied();
    ScrollArea::vertical()
        .id_salt("history")
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            let from_file = tab.source.is_some();
            let first = if from_file { "Open" } else { "New" };
            let first = ui.selectable_label(applied == 0, first);
            if first.clicked() {
                *action = Some(Action::Jump(0));
            }
            for (i, label) in tab.history.labels().enumerate() {
                let step = i + 1;
                let source = tab.history_source == crate::history_source::HistorySource::Step(step);
                let text = RichText::new(if source {
                    format!("{label}  (brush source)")
                } else {
                    label.to_owned()
                });
                let text = if step > applied { text.weak() } else { text };
                let row = ui.selectable_label(step == applied, text);
                if row.clicked() {
                    *action = Some(Action::Jump(step));
                }
                row.context_menu(|ui| {
                    if ui.button("Go to this step").clicked() {
                        *action = Some(Action::Jump(step));
                        ui.close();
                    }
                    if ui.button("Snapshot the current state").clicked() {
                        *action = Some(Action::NewSnapshot);
                        ui.close();
                    }
                    if ui.button("Paint from this step (History Brush)").clicked() {
                        *action = Some(Action::Source(step));
                        ui.close();
                    }
                    if ui.button("Copy step name").clicked() {
                        *action = Some(Action::CopyName(label.to_owned()));
                        ui.close();
                    }
                });
            }
        });
}
