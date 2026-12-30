//! 0.2 Phase 1: autosave and recovery after a crash.

#![allow(clippy::unwrap_used)]

mod common;
mod support;

use common::{run_command, settle};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::recovery;
use photogon_core::Document;
use support::{App, harness_in, scratch_config};

fn start_with_edit(h: &mut App) {
    h.state_mut()
        .new_untitled(Document::new(64, 48, Some([255; 4])));
    settle(h);
    run_command(h, Command::NewLayer);
    let ctx = h.ctx.clone();
    h.state_mut().autosave_now(&ctx);
    settle(h);
}

#[test]
fn unsaved_work_comes_back_after_a_simulated_crash() {
    let config = scratch_config("crash");
    {
        let mut h = harness_in(&config);
        start_with_edit(&mut h);
        assert_eq!(recovery::scan(&config.recovery_dir()).len(), 1);
        // The app is dropped here without closing a tab or saving: a crash.
    }
    let mut h = harness_in(&config);
    h.step();
    let offered = matches!(&h.state().dialog, Some(Dialog::Recover(list)) if list.len() == 1);
    assert!(offered, "the next launch offers the lost document");

    h.get_by_role_and_label(egui::Role::Button, "Open them")
        .click();
    settle(&mut h);
    let tab = h.state().tab().unwrap();
    assert!(tab.name.ends_with("(recovered)"), "named {}", tab.name);
    assert_eq!(
        tab.doc.layer_count(),
        2,
        "the edit made before the crash is back"
    );
    assert!(tab.modified(), "recovered work counts as unsaved");
    assert!(
        recovery::scan(&config.recovery_dir()).is_empty(),
        "the copy is used up"
    );
}

#[test]
fn discarding_recovered_work_deletes_it() {
    let config = scratch_config("discard");
    {
        let mut h = harness_in(&config);
        start_with_edit(&mut h);
    }
    let mut h = harness_in(&config);
    h.step();
    h.get_by_role_and_label(egui::Role::Button, "Discard them")
        .click();
    h.step();
    assert!(recovery::scan(&config.recovery_dir()).is_empty());
    let mut again = harness_in(&config);
    again.step();
    assert!(again.state().dialog.is_none(), "nothing is offered twice");
}

#[test]
fn closing_a_document_removes_its_recovery_copy() {
    let config = scratch_config("close");
    let mut h = harness_in(&config);
    start_with_edit(&mut h);
    assert_eq!(recovery::scan(&config.recovery_dir()).len(), 1);
    h.state_mut().close_tab(0);
    h.step();
    assert!(recovery::scan(&config.recovery_dir()).is_empty());
}

#[test]
fn an_unchanged_document_is_not_autosaved() {
    let config = scratch_config("clean");
    let mut h = harness_in(&config);
    h.state_mut()
        .new_untitled(Document::new(32, 32, Some([255; 4])));
    settle(&mut h);
    let ctx = h.ctx.clone();
    h.state_mut().autosave_now(&ctx);
    settle(&mut h);
    assert!(recovery::scan(&config.recovery_dir()).is_empty());
}

#[test]
fn autosave_waits_for_the_interval_and_skips_unchanged_work() {
    let config = scratch_config("interval");
    let mut h = harness_in(&config);
    h.state_mut().settings.autosave_minutes = 1;
    h.state_mut()
        .new_untitled(Document::new(32, 32, Some([255; 4])));
    settle(&mut h);
    run_command(&mut h, Command::NewLayer);
    // Less than a minute has passed on the harness clock.
    for _ in 0..30 {
        h.step();
    }
    assert!(recovery::scan(&config.recovery_dir()).is_empty());
}

#[test]
fn work_is_kept_when_the_system_ends_the_program_without_asking() {
    let config = scratch_config("ended");
    let mut h = harness_in(&config);
    h.state_mut()
        .new_untitled(Document::new(64, 48, Some([255; 4])));
    settle(&mut h);
    eframe::App::on_exit(h.state_mut());
    let kept = || recovery::scan(&config.recovery_dir()).len();
    assert_eq!(kept(), 0, "nothing was changed");
    run_command(&mut h, Command::NewLayer);
    eframe::App::on_exit(h.state_mut());
    assert_eq!(kept(), 1);
}
