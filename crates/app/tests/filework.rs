//! 0.2 Phase 1: Open Recent, Revert, Save a Copy, Place, drag and drop, tabs
//! and snapshots.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, run_command, settle, temp_path, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon_core::Document;
use photogon_core::io;

/// What the window system hands over when a file is dropped on it.
#[derive(Debug)]
struct Dropped(std::path::PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

fn write_project(name: &str, doc: &Document) -> std::path::PathBuf {
    let path = temp_path(name);
    io::save(doc, &path).unwrap();
    path
}

fn open(h: &mut App, path: &std::path::Path) {
    let ctx = h.ctx.clone();
    h.state_mut().open_path(&ctx, path.to_owned());
    settle(h);
}

fn layers(h: &App) -> usize {
    h.state().tab().unwrap().doc.layer_count()
}

#[test]
fn opened_files_go_to_the_top_of_the_recent_list_once() {
    let a = write_project("recent-a.photogon", &Document::new(20, 20, Some([255; 4])));
    let b = write_project("recent-b.photogon", &Document::new(30, 30, Some([255; 4])));
    let mut h = common::harness();
    for path in [&a, &b, &a] {
        open(&mut h, path);
    }
    assert_eq!(h.state().settings.recent, vec![a, b]);
}

#[test]
fn a_recent_file_that_has_gone_is_dropped_from_the_list() {
    let gone = temp_path("recent-gone.photogon");
    let mut h = common::harness();
    h.state_mut().remember_file(&gone);
    open(&mut h, &gone);
    assert!(h.state().settings.recent.is_empty());
    assert!(matches!(h.state().dialog, Some(Dialog::Message { .. })));
}

#[test]
fn revert_reads_the_file_again_as_one_step() {
    let path = write_project("revert.photogon", &Document::new(40, 30, Some([255; 4])));
    let mut h = common::harness();
    open(&mut h, &path);
    assert!(!Command::Revert.enabled(h.state()), "nothing to lose yet");
    run_command(&mut h, Command::NewLayer);
    assert_eq!(layers(&h), 2);
    assert!(h.state().tab().unwrap().modified());

    run_command(&mut h, Command::Revert);
    settle(&mut h);
    assert_eq!(layers(&h), 1);
    let tab = h.state().tab().unwrap();
    assert!(!tab.modified());
    assert_eq!(h.state().tabs.len(), 1);
    // As in Photoshop, going back takes the work out of the bin again.
    run_command(&mut h, Command::Undo);
    assert_eq!(layers(&h), 2);
    assert!(h.state().tab().unwrap().modified());
}

#[test]
fn save_a_copy_leaves_the_tab_unsaved_and_unrenamed() {
    let mut h = with_document(50, 40);
    run_command(&mut h, Command::NewLayer);
    let copy = temp_path("a-copy.photogon");
    let _ = std::fs::remove_file(&copy);
    h.state_mut().picker = Box::new(FixedPicker(copy.clone()));
    run_command(&mut h, Command::SaveCopy);
    settle(&mut h);
    assert!(copy.exists());
    let tab = h.state().tab().unwrap();
    assert!(tab.path.is_none(), "the tab did not move to the copy");
    assert!(tab.modified(), "the work is still unsaved");
    let back = io::open(&copy).unwrap();
    assert_eq!(back.doc.layer_count(), 2);
}

#[test]
fn files_dropped_on_the_window_open_in_new_tabs() {
    let path = write_project("dropped.photogon", &Document::new(24, 24, Some([255; 4])));
    let mut h = with_document(10, 10);
    h.input_mut()
        .dropped_files
        .push(std::sync::Arc::new(Dropped(path)));
    h.step();
    settle(&mut h);
    assert_eq!(h.state().tabs.len(), 2);
    assert_eq!(h.state().tab().unwrap().doc.width, 24);
}

fn three_tabs() -> App {
    let mut h = common::harness();
    for size in [10, 20, 30] {
        h.state_mut()
            .new_untitled(Document::new(size, size, Some([255; 4])));
    }
    settle(&mut h);
    h
}

fn widths(h: &App) -> Vec<u32> {
    h.state().tabs.iter().map(|t| t.doc.width).collect()
}

#[test]
fn moving_a_tab_keeps_the_same_document_current() {
    let mut h = three_tabs();
    h.state_mut().switch_to(0);
    h.state_mut().move_tab(0, 2);
    assert_eq!(widths(&h), [20, 30, 10]);
    assert_eq!(
        h.state().current,
        2,
        "the moved tab is still the current one"
    );
    h.state_mut().switch_to(1);
    h.state_mut().move_tab(2, 0);
    assert_eq!(widths(&h), [10, 20, 30]);
    assert_eq!(
        h.state().tab().unwrap().doc.width,
        30,
        "the current document did not change"
    );
}

#[test]
fn close_others_asks_about_unsaved_work_and_cancel_stops() {
    let mut h = three_tabs();
    h.state_mut().switch_to(0);
    run_command(&mut h, Command::NewLayer);
    h.state_mut().switch_to(1);
    run_command(&mut h, Command::CloseOthers);
    for _ in 0..5 {
        h.step();
    }
    assert!(
        matches!(h.state().dialog, Some(Dialog::ConfirmClose { .. })),
        "asks first"
    );
    h.get_by_role_and_label(egui::Role::Button, "Cancel")
        .click();
    settle(&mut h);
    for _ in 0..5 {
        h.step();
    }
    assert!(h.state().dialog.is_none());
    assert!(
        h.state().tabs.iter().any(|t| t.modified()),
        "unsaved tab is still open"
    );
    assert!(h.state().tabs.len() >= 2, "cancel stopped the rest");
}

#[test]
fn close_all_discards_only_what_the_user_agrees_to() {
    let mut h = three_tabs();
    run_command(&mut h, Command::CloseAll);
    for _ in 0..10 {
        h.step();
    }
    assert!(
        h.state().tabs.is_empty(),
        "unmodified tabs close without asking"
    );
}

#[test]
fn a_snapshot_restores_as_one_undo_step() {
    let mut h = with_document(60, 60);
    run_command(&mut h, Command::NewSnapshot);
    run_command(&mut h, Command::NewLayer);
    run_command(&mut h, Command::NewLayer);
    assert_eq!(layers(&h), 3);
    h.state_mut().tab_mut().unwrap().restore_snapshot(0);
    assert_eq!(layers(&h), 1);
    h.state_mut().tab_mut().unwrap().undo();
    assert_eq!(layers(&h), 3, "undo brings the later work back");
}

#[test]
fn the_history_limit_applies_to_open_and_new_tabs() {
    let mut h = with_document(40, 40);
    h.state_mut().settings.history_limit = 5;
    h.state_mut().apply_history_limit();
    for _ in 0..9 {
        run_command(&mut h, Command::NewLayer);
    }
    assert_eq!(h.state().tab().unwrap().history.applied(), 5);
    h.state_mut().new_untitled(Document::new(10, 10, None));
    assert_eq!(
        h.state().tab().unwrap().history.limit(),
        5,
        "new tabs follow the setting too"
    );
}

#[test]
fn ctrl_tab_goes_round_the_open_documents() {
    let mut h = three_tabs();
    let start = h.state().current;
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Tab);
    settle(&mut h);
    assert_eq!(h.state().current, (start + 1) % 3);
    let back = egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT);
    h.key_press_modifiers(back, egui::Key::Tab);
    settle(&mut h);
    assert_eq!(h.state().current, start);
}
