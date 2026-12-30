//! Recording and playing actions through the Actions panel.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, frames, pixel, run_command, settle, temp_path, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::workspace::layout::PanelId;
use photogon_core::automate::Step;
use photogon_core::transform::Turn;

fn with_panel(w: u32, h: u32) -> App {
    let mut app = with_document(w, h);
    // A floating window, so the whole panel is on screen.
    common::float_panel(&mut app, PanelId::Actions, [320.0, 700.0]);
    app
}

fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    frames(h);
    settle(h);
}

fn record_invert_and_turn(h: &mut App) {
    click(h, "Record");
    assert!(h.state().is_recording());
    run_command(h, Command::Invert);
    run_command(h, Command::ImageClockwise);
    frames(h);
    click(h, "Stop Recording");
}

#[test]
fn recording_writes_down_adjustments_and_turns() {
    let mut h = with_panel(60, 40);
    record_invert_and_turn(&mut h);
    let actions = &h.state().settings.actions;
    assert_eq!(actions.len(), 1);
    assert_eq!(
        actions[0].steps,
        [
            Step::Adjust(photogon_core::adjust::Adjustment::Invert),
            Step::Turn(Turn::Clockwise)
        ]
    );
    assert!(!h.state().is_recording());
    // The panel lists what was recorded.
    h.get_by_label("1. Adjustment: Invert");
    h.get_by_label("2. Rotate 90° clockwise");
}

#[test]
fn playing_an_action_is_one_undo_step_on_another_picture() {
    let mut h = with_panel(60, 40);
    record_invert_and_turn(&mut h);
    // A different picture, so the action is not just undone and redone.
    let doc = photogon_core::Document::new(80, 20, Some([200, 40, 40, 255]));
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    let before = h.state().tab().unwrap().history.applied();
    click(&mut h, "Action 1");
    click(&mut h, "Play");
    let tab = h.state().tab().unwrap();
    assert_eq!((tab.doc.width, tab.doc.height), (20, 80));
    assert_eq!(pixel(&h, 5, 5), [55, 215, 215, 255]);
    assert_eq!(tab.history.applied(), before + 1, "one undo step");
    assert_eq!(tab.history.labels().last(), Some("Play Action"));
    run_command(&mut h, Command::Undo);
    assert_eq!(h.state().tab().unwrap().doc.width, 80);
    assert_eq!(pixel(&h, 5, 5), [200, 40, 40, 255]);
}

#[test]
fn an_action_that_cannot_run_changes_nothing_and_says_why() {
    let mut h = with_panel(60, 40);
    h.state_mut()
        .settings
        .actions
        .push(photogon_core::automate::Action {
            name: "Too big".into(),
            description: String::new(),
            steps: vec![
                Step::Flatten,
                Step::ImageSize {
                    width: 0,
                    height: 10,
                    method: Default::default(),
                    styles: true,
                },
            ],
        });
    frames(&mut h);
    let before = h.state().tab().unwrap().history.applied();
    click(&mut h, "Too big");
    click(&mut h, "Play");
    let state = h.state();
    assert_eq!(state.tab().unwrap().history.applied(), before);
    assert!(state.status.contains("Too big"), "{}", state.status);
}

#[test]
fn edits_that_cannot_be_recorded_are_said_so() {
    let mut h = with_panel(60, 40);
    click(&mut h, "Record");
    run_command(&mut h, Command::Invert);
    h.state_mut()
        .tab_mut()
        .unwrap()
        .edit("Paint something", |d| d.info.dpi = 99.0);
    h.state_mut()
        .tab_mut()
        .unwrap()
        .edit("Move something", |d| d.info.dpi = 101.0);
    frames(&mut h);
    click(&mut h, "Stop Recording");
    let status = &h.state().status;
    assert!(status.contains("could not be recorded"), "{status}");
    assert!(status.contains("Paint something"), "{status}");
}

#[test]
fn an_empty_recording_makes_no_action() {
    let mut h = with_panel(60, 40);
    click(&mut h, "Record");
    click(&mut h, "Stop Recording");
    assert!(h.state().settings.actions.is_empty());
    assert!(h.state().status.contains("Nothing was recorded"));
}

#[test]
fn actions_are_saved_and_loaded_as_a_file_and_stay_in_the_settings() {
    let mut h = with_panel(60, 40);
    record_invert_and_turn(&mut h);
    let path = temp_path("actions.json");
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    click(&mut h, "Save Actions…");
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("photogon-actions")
    );
    click(&mut h, "Load Actions…");
    assert_eq!(h.state().settings.actions.len(), 2);
    // Something that is not a Photogon actions file is refused, plainly.
    std::fs::write(&path, b"8BAT binary").unwrap();
    click(&mut h, "Load Actions…");
    assert_eq!(h.state().settings.actions.len(), 2);
    assert!(h.state().status.contains(".atn"), "{}", h.state().status);
    // The settings file keeps them.
    let json = h.state().settings.to_json();
    let back: photogon::settings::Settings = serde_json::from_str(&json).unwrap();
    assert_eq!(back.actions, h.state().settings.actions);
}

#[test]
fn an_action_this_version_cannot_read_is_dropped_not_fatal() {
    let json = r#"{"actions":[{"name":"Known","steps":["Flatten"]},
        {"name":"Future","steps":[{"HologramFilter":3}]}]}"#;
    let settings: photogon::settings::Settings = serde_json::from_str(json).unwrap();
    // The action with a step from the future is left out; the settings file
    // is still read and the other action is kept.
    assert_eq!(settings.actions.len(), 1);
    assert_eq!(settings.actions[0].name, "Known");
}

#[test]
fn renaming_duplicating_and_deleting() {
    let mut h = with_panel(60, 40);
    record_invert_and_turn(&mut h);
    click(&mut h, "Action 1");
    click(&mut h, "Duplicate");
    assert_eq!(h.state().settings.actions[1].name, "Action 1 copy");
    h.state_mut().workspace.automation.name = "Mine".into();
    frames(&mut h);
    click(&mut h, "Rename");
    assert_eq!(h.state().settings.actions[1].name, "Mine");
    click(&mut h, "Delete");
    assert_eq!(h.state().settings.actions.len(), 1);
}
