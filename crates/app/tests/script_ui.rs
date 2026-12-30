//! Run Script and Variables through the window.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, frames, run_command, settle, temp_path, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;

fn type_script(h: &mut App, text: &str) {
    if let Some(Dialog::Script(d)) = &mut h.state_mut().dialog {
        d.text = text.to_owned();
    }
    frames(h);
}

#[test]
fn a_script_changes_the_picture_as_one_undo_step() {
    let mut h = with_document(200, 100);
    run_command(&mut h, Command::RunScript);
    frames(&mut h);
    type_script(&mut h, "fit(50, 50); log(\"ok\");");
    let before = h.state().tab().unwrap().history.applied();
    h.get_by_label("Run").click();
    frames(&mut h);
    settle(&mut h);
    let tab = h.state().tab().unwrap();
    assert_eq!((tab.doc.width, tab.doc.height), (50, 25));
    assert_eq!(tab.history.applied(), before + 1);
    assert_eq!(tab.history.labels().last(), Some("Run Script"));
    assert!(h.state().dialog.is_none());
    assert!(h.state().status.contains("ok"), "{}", h.state().status);
}

#[test]
fn a_script_with_a_mistake_is_not_run_and_says_where() {
    let mut h = with_document(60, 40);
    run_command(&mut h, Command::RunScript);
    frames(&mut h);
    type_script(&mut h, "resize(10, 10);\nlet x = ;");
    h.get_by_label("Check").click();
    frames(&mut h);
    let Some(Dialog::Script(d)) = &h.state().dialog else {
        panic!("closed");
    };
    assert!(!d.ok && d.note.contains("line 2"), "{}", d.note);
    h.get_by_label("Run").click();
    frames(&mut h);
    settle(&mut h);
    assert_eq!(h.state().tab().unwrap().doc.width, 60, "nothing ran");
    assert!(
        h.state().dialog.is_some(),
        "the window stays so it can be fixed"
    );
}

#[test]
fn a_script_that_fails_while_running_leaves_the_picture_and_is_kept_for_next_time() {
    let mut h = with_document(60, 40);
    run_command(&mut h, Command::RunScript);
    frames(&mut h);
    type_script(&mut h, "resize(10, 10); set_visible(\"Nope\", true);");
    h.get_by_label("Run").click();
    frames(&mut h);
    settle(&mut h);
    assert_eq!(h.state().tab().unwrap().doc.width, 60);
    assert!(h.state().status.contains("Nope"), "{}", h.state().status);
    run_command(&mut h, Command::RunScript);
    frames(&mut h);
    let Some(Dialog::Script(d)) = &h.state().dialog else {
        panic!("closed");
    };
    assert!(d.text.contains("Nope"), "the last script comes back");
}

#[test]
fn scripts_are_saved_and_opened_as_files() {
    let mut h = with_document(60, 40);
    run_command(&mut h, Command::RunScript);
    frames(&mut h);
    type_script(&mut h, "log(\"saved\");");
    let path = temp_path("s.rhai");
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    h.get_by_label("Save…").click();
    frames(&mut h);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "log(\"saved\");");
    std::fs::write(&path, "flatten();").unwrap();
    h.get_by_label("Open…").click();
    frames(&mut h);
    let Some(Dialog::Script(d)) = &h.state().dialog else {
        panic!("closed");
    };
    assert_eq!(d.text, "flatten();");
}

#[test]
fn recording_keeps_a_script_as_a_step() {
    let mut h = with_document(60, 40);
    h.state_mut().start_recording();
    run_command(&mut h, Command::RunScript);
    frames(&mut h);
    type_script(&mut h, "turn(\"half\");");
    h.get_by_label("Run").click();
    frames(&mut h);
    settle(&mut h);
    h.state_mut().stop_recording();
    let steps = &h.state().settings.actions[0].steps;
    assert_eq!(
        steps,
        &[photogon_core::automate::Step::Script(
            "turn(\"half\");".into()
        )]
    );
}
