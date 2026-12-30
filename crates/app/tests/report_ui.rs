//! Help > Save Test Report…: what it holds, what it leaves out, and that it is
//! saved as it is shown.

#![allow(clippy::unwrap_used)]

mod common;

use common::{FixedPicker, frames, with_document};
use egui_kittest::kittest::Queryable;
use photogon::dialogs::Dialog;

fn open_report(h: &mut common::App) -> String {
    h.get_by_label("Help").click();
    frames(h);
    h.get_by_label_contains("Save Test Report…").click();
    frames(h);
    match &h.state().dialog {
        Some(Dialog::Report(d)) => d.text.clone(),
        _ => panic!("no report"),
    }
}

#[test]
fn it_tells_what_photogon_runs_on() {
    let mut h = with_document(40, 30);
    let text = open_report(&mut h);
    assert!(text.contains(env!("CARGO_PKG_VERSION")), "{text}");
    for row in [
        "System",
        "Processor",
        "Memory",
        "Graphics card",
        "Screen",
        "Interface size",
        "Pen",
        "Running for",
    ] {
        assert!(text.lines().any(|l| l.starts_with(row)), "{row}: {text}");
    }
    assert!(
        text.contains("40 x 30 pixels, RGB, 8 bits, 1 layer"),
        "{text}"
    );
}

#[test]
fn a_problem_is_in_it_without_the_name_of_the_file() {
    let mut h = with_document(40, 30);
    let lines = vec!["Ann at the lake.psd: it is damaged".to_owned()];
    h.state_mut().warn("Could not open the file", lines);
    h.state_mut().dialog = None;
    h.state_mut().status = "The brush \"Ann's best\" could not be saved: disk full".into();
    frames(&mut h);
    let name = h.state().tabs[0].name.clone();
    let text = open_report(&mut h);
    assert!(
        text.contains("Could not open the file: …: it is damaged"),
        "{text}"
    );
    assert!(!text.contains("Ann") && !text.contains("lake"), "{text}");
    assert!(!text.contains(&name), "{name}: {text}");
}

#[test]
fn it_is_saved_with_what_was_written_in_it() {
    let path = std::env::temp_dir().join(format!("report-{}.txt", std::process::id()));
    let mut h = with_document(40, 30);
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    open_report(&mut h);
    if let Some(Dialog::Report(d)) = &mut h.state_mut().dialog {
        d.text = d.text.replacen("What I did:", "What I did: painted", 1);
    }
    frames(&mut h);
    h.get_by_label("Save…").click();
    frames(&mut h);
    assert!(h.state().dialog.is_none());
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(
        text.contains("What I did: painted") && text.contains("Memory"),
        "{text}"
    );
}
