//! Closing the window with unsaved work.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::PathBuf;

use common::{App, FixedPicker, settle, temp_path, with_document};
use egui::{ViewportCommand, ViewportEvent, ViewportId};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::files::{FilePicker, Filter};

/// A file dialog that the user dismisses.
struct Dismissed;

impl FilePicker for Dismissed {
    fn open(&mut self, _: Option<&eframe::Frame>) -> Option<PathBuf> {
        None
    }

    fn save(&mut self, _: Option<&eframe::Frame>, _: &str, _: &[Filter]) -> Option<PathBuf> {
        None
    }
}

fn sent(h: &App, command: &ViewportCommand) -> bool {
    let output = h.output().viewport_output.get(&ViewportId::ROOT);
    output.is_some_and(|v| v.commands.contains(command))
}

/// Presses the window's close button; true if the app refused to close.
fn close_window(h: &mut App) -> bool {
    let viewport = h.input_mut().viewports.entry(ViewportId::ROOT).or_default();
    viewport.events.push(ViewportEvent::Close);
    h.step();
    sent(h, &ViewportCommand::CancelClose)
}

fn edited() -> App {
    let mut h = with_document(100, 80);
    let ctx = h.ctx.clone();
    h.state_mut().run(&ctx, Command::NewLayer);
    settle(&mut h);
    h
}

fn press(h: &mut App, label: &str) {
    for _ in 0..3 {
        h.step();
    }
    h.get_by_label(label).click();
}

/// Steps until the app asks the window to close.
fn closes(h: &mut App) -> bool {
    (0..200).any(|_| {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(3));
        sent(h, &ViewportCommand::Close)
    })
}

#[test]
fn nothing_unsaved_closes_at_once() {
    let mut h = with_document(100, 80);
    assert!(!close_window(&mut h));
}

#[test]
fn unsaved_work_is_asked_about_and_cancel_keeps_it() {
    let mut h = edited();
    assert!(close_window(&mut h));
    press(&mut h, "Cancel");
    assert!(!closes(&mut h));
    assert_eq!(h.state().tabs.len(), 1);
    assert!(!h.state().quitting);
}

#[test]
fn discard_then_quits() {
    let mut h = edited();
    assert!(close_window(&mut h));
    press(&mut h, "Discard");
    assert!(closes(&mut h));
}

#[test]
fn save_writes_the_file_then_quits() {
    let mut h = edited();
    let path = temp_path("quit.photogon");
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    assert!(close_window(&mut h));
    press(&mut h, "Save");
    assert!(closes(&mut h));
    assert!(path.exists());
}

#[test]
fn dismissing_the_save_dialog_stays_open() {
    let mut h = edited();
    h.state_mut().picker = Box::new(Dismissed);
    assert!(close_window(&mut h));
    press(&mut h, "Save");
    assert!(!closes(&mut h));
    assert_eq!(h.state().tabs.len(), 1);
}
