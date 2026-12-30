//! The Export window, several sizes, the file size shown, Quick Export and
//! saving a PSB (0.2 Phase 10).

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, settle, temp_path, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::{Dialog, ExportSettings, SizeMode, SizeRow};
use photogon::files::FileRequest;
use photogon::settings::{ExportKind, Settings};
use photogon_core::io;

fn open_export(h: &mut App, edit: impl FnOnce(&mut ExportSettings)) {
    let mut settings = ExportSettings::default();
    // Work the size out at once: the wait is for people dragging sliders.
    settings.estimate.delay = 0.0;
    edit(&mut settings);
    h.state_mut().dialog = Some(Dialog::Export(settings));
    h.step();
    h.step();
}

fn pick(h: &mut App, name: &str) -> std::path::PathBuf {
    let path = temp_path(name);
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    path
}

#[test]
fn the_window_offers_every_file_type_and_writes_a_gif() {
    let mut h = with_document(80, 60);
    open_export(&mut h, |s| s.kind = ExportKind::Gif);
    h.get_by_label("Export As");
    h.get_by_label("File type");
    let path = pick(&mut h, "ui.gif");
    h.get_by_label("Export…").click();
    settle(&mut h);
    let doc = io::open(&path).unwrap().doc;
    assert_eq!((doc.width, doc.height), (80, 60));
}

#[test]
fn every_file_type_has_a_name_a_filter_and_a_format() {
    for kind in ExportKind::ALL {
        let format = kind.format(80, false);
        assert!(kind.filter().1.contains(&format.extension()) || format.extension() == "jpg");
        assert!(!kind.label().is_empty());
    }
}

#[test]
fn the_expected_file_size_shows_up_in_the_background() {
    let mut h = with_document(200, 100);
    open_export(&mut h, |_| {});
    let mut found = false;
    for _ in 0..400 {
        h.step();
        if h.query_by_label_contains("About ").is_some() {
            found = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(found, "no size appeared");
    // The pixel size is shown next to it.
    h.get_by_label_contains("200 × 100 pixels");
}

#[test]
fn a_new_size_row_shows_its_own_pixel_size() {
    let mut h = with_document(200, 100);
    open_export(&mut h, |s| s.rows.push(SizeRow::half()));
    h.get_by_label_contains("100 × 50 pixels");
    h.get_by_label_contains("200 × 100 pixels");
    assert_eq!(h.get_all_by_label("File name ending").count(), 2);
}

#[test]
fn a_size_row_can_be_removed_and_added() {
    let mut h = with_document(200, 100);
    open_export(&mut h, |s| s.rows.push(SizeRow::half()));
    h.get_all_by_label("Remove").next().unwrap().click();
    common::frames(&mut h);
    let rows = |h: &App| match &h.state().dialog {
        Some(Dialog::Export(s)) => s.rows.len(),
        _ => 0,
    };
    assert_eq!(rows(&h), 1);
    h.get_by_label("Add another size").click();
    common::frames(&mut h);
    assert_eq!(rows(&h), 2);
}

#[test]
fn several_sizes_write_several_files() {
    let mut h = with_document(200, 100);
    open_export(&mut h, |s| s.rows.push(SizeRow::half()));
    let path = pick(&mut h, "multi.png");
    h.get_by_label("Export…").click();
    settle(&mut h);
    let full = io::open(&path).unwrap().doc;
    let half = io::open(&path.with_file_name("multi_50pct.png"))
        .unwrap()
        .doc;
    assert_eq!((full.width, half.width), (200, 100));
}

#[test]
fn two_sizes_with_one_name_are_flagged_before_anything_is_written() {
    let mut h = with_document(200, 100);
    open_export(&mut h, |s| {
        let mut same = SizeRow::half();
        same.suffix = Some(String::new());
        s.rows.push(same);
    });
    h.get_by_label_contains("would both be written");
}

#[test]
fn a_size_can_be_a_width() {
    let mut h = with_document(200, 100);
    open_export(&mut h, |s| {
        s.rows[0].mode = SizeMode::Width;
        s.rows[0].value = 50;
    });
    h.get_by_label_contains("50 × 25 pixels");
    let path = pick(&mut h, "width.png");
    h.get_by_label("Export…").click();
    settle(&mut h);
    assert_eq!(io::open(&path).unwrap().doc.width, 50);
}

fn quick(h: &mut App) {
    let tab = h.state().tab().unwrap().id;
    h.state_mut()
        .requests
        .push(FileRequest::QuickExport { tab });
    settle(h);
}

#[test]
fn quick_export_writes_next_to_the_saved_document_without_asking() {
    let mut h = with_document(40, 30);
    let saved = temp_path("quick-doc.photogon");
    h.state_mut().tab_mut().unwrap().path = Some(saved.clone());
    h.state_mut().tab_mut().unwrap().name = "quick-doc.photogon".into();
    h.state_mut().settings.quick_export.kind = ExportKind::Bmp;
    let never = pick(&mut h, "should-not-exist.bmp");
    quick(&mut h);
    let written = saved.with_extension("bmp");
    assert_eq!(io::open(&written).unwrap().doc.width, 40);
    assert!(!never.exists(), "the file dialog was not needed");
    assert!(h.state().status.contains("Quick exported"));
}

#[test]
fn quick_export_asks_when_the_document_was_never_saved() {
    let mut h = with_document(40, 30);
    h.state_mut().settings.quick_export.kind = ExportKind::Tga;
    let path = pick(&mut h, "asked.tga");
    quick(&mut h);
    assert_eq!(io::open(&path).unwrap().doc.height, 30);
}

#[test]
fn quick_export_can_be_set_to_ask_every_time() {
    let mut h = with_document(40, 30);
    h.state_mut().tab_mut().unwrap().path = Some(temp_path("ask-doc.photogon"));
    h.state_mut().settings.quick_export.ask = true;
    let path = pick(&mut h, "ask-chosen.png");
    quick(&mut h);
    assert!(path.exists());
    assert!(!temp_path("ask-doc.png").exists());
}

#[test]
fn quick_export_is_a_menu_command_and_a_preference() {
    let mut h = with_document(40, 30);
    assert!(Command::QuickExport.enabled(h.state()));
    h.state_mut()
        .open_preferences(photogon::dialogs::PrefsPage::Export);
    h.step();
    h.step();
    h.get_by_label("Quick Export file type");
    h.get_by_label("Ask for a file name every time");
}

#[test]
fn quick_export_needs_a_document() {
    let mut h = common::harness();
    h.step();
    assert!(!Command::QuickExport.enabled(h.state()));
}

#[test]
fn old_settings_files_get_the_default_quick_export() {
    let settings: Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(settings.quick_export.kind, ExportKind::Png);
    let kept: Settings =
        serde_json::from_str(r#"{"quick_export":{"kind":"Jpeg","quality":70}}"#).unwrap();
    assert_eq!(
        (kept.quick_export.kind, kept.quick_export.quality),
        (ExportKind::Jpeg, 70)
    );
    assert!(!kept.quick_export.ask);
}

#[test]
fn save_as_can_write_a_psb() {
    let mut h = with_document(60, 40);
    let path = pick(&mut h, "big.psb");
    let tab = h.state().tab().unwrap().id;
    h.state_mut().requests.push(FileRequest::Save {
        tab,
        choose: true,
        close: false,
    });
    settle(&mut h);
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[..4], b"8BPS");
    assert_eq!(
        u16::from_be_bytes([bytes[4], bytes[5]]),
        2,
        "version 2 is PSB"
    );
    assert_eq!(io::open(&path).unwrap().doc.width, 60);
}
