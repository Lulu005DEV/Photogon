//! Brush presets on disk, Define Brush Tip and the .abr import.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::{FixedPicker, choose, drag, run_command, settle, temp_path, with_document};
use egui_kittest::kittest::{NodeT, Queryable};
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::settings::Config;
use photogon::tools::Tool;
use photogon_core::paint::TipKind;

/// A tall window, so every Brush Settings heading is on screen, with its
/// settings folder in `dir`.
fn app_in(dir: &Path) -> common::App {
    let config = Config::in_dir(dir);
    let mut h: common::App = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1360.0, 2200.0))
        .with_step_dt(1.0 / 60.0)
        .build_eframe(move |cc| photogon::PhotogonApp::with_config(&cc.egui_ctx, Some(config)));
    let doc = photogon_core::Document::new(120, 80, Some([255; 4]));
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    h
}

fn fresh_dir(tag: &str) -> std::path::PathBuf {
    let dir = temp_path(tag);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn open_settings(h: &mut common::App) {
    common::only_panel(h, photogon::workspace::layout::PanelId::BrushSettings);
    h.run_steps(25);
    common::click(h, "Brush Presets");
    for _ in 0..25 {
        h.step();
    }
}

#[test]
fn presets_are_saved_picked_and_deleted_and_survive_a_restart() {
    let dir = fresh_dir("presets");
    let mut h = app_in(&dir);
    choose(&mut h, Tool::Brush);
    open_settings(&mut h);
    h.state_mut().tools.options.brush.size = 77.0;
    h.state_mut().brushes.name = "Chalk".into();
    h.step();
    h.get_by_label("Save preset").click();
    h.step();
    h.step();
    assert!(dir.join("brushes/chalk.json").exists());
    assert_eq!(h.state().brushes.presets.len(), 1);

    h.state_mut().tools.options.brush.size = 10.0;
    h.get_by_label("Brush preset").click();
    for _ in 0..4 {
        h.step();
    }
    h.get_by_label("Chalk").click();
    h.step();
    assert_eq!(h.state().tools.options.brush.size, 77.0);

    // A second run reads the folder again.
    let again = app_in(&dir);
    assert_eq!(again.state().brushes.presets[0].name, "Chalk");
    assert_eq!(again.state().brushes.presets[0].settings.size, 77.0);

    h.get_by_label("Delete preset").click();
    h.step();
    assert!(h.state().brushes.presets.is_empty());
    assert!(!dir.join("brushes/chalk.json").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_needs_a_name() {
    let dir = fresh_dir("noname");
    let mut h = app_in(&dir);
    choose(&mut h, Tool::Brush);
    open_settings(&mut h);
    h.step();
    assert!(h.get_by_label("Save preset").accesskit_node().is_disabled());
    assert!(
        h.get_by_label("Delete preset")
            .accesskit_node()
            .is_disabled()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn define_brush_tip_turns_the_picture_into_a_picture_tip() {
    let mut h = with_document(120, 80);
    choose(&mut h, Tool::Pencil);
    h.state_mut().tools.options.pencil.size = 6.0;
    drag(&mut h, (30.0, 40.0), (70.0, 40.0));
    let before = h.state().tab().unwrap().history.applied();
    run_command(&mut h, Command::DefineBrushTip);
    let tip = h.state().tools.images.tip.clone().unwrap();
    assert_eq!((tip.w, tip.h), (120, 80));
    assert_eq!(tip.data[40 * 120 + 50], 255, "the stroke is ink");
    assert_eq!(tip.data[10 * 120 + 10], 0, "white paper is not");
    assert_eq!(h.state().tools.options.pencil.tip, TipKind::Sampled);
    assert_eq!(h.state().brushes.presets.len(), 1);
    assert_eq!(
        h.state().tab().unwrap().history.applied(),
        before,
        "not an edit"
    );
}

/// A version 1 file with one computed brush and one 3 by 2 sampled tip.
fn tiny_abr() -> Vec<u8> {
    let mut out = vec![0, 1, 0, 2];
    // 30% apart, 45 across, 60% round, turned by 20, 70% hard.
    out.extend([0, 1, 0, 0, 0, 14, 0, 0, 0, 0]);
    out.extend([0, 30, 0, 45, 0, 60, 0, 20, 0, 70]);
    let mut body = vec![0u8; 6 + 9];
    for v in [0i32, 0, 2, 3] {
        body.extend(v.to_be_bytes());
    }
    body.extend([0, 8, 0]);
    body.extend([0, 128, 255, 255, 128, 0]);
    out.extend([0, 2]);
    out.extend((body.len() as u32).to_be_bytes());
    out.extend(body);
    out
}

#[test]
fn importing_an_abr_file_adds_its_brushes_in_a_folder_and_exporting_writes_them() {
    let path = temp_path("small.abr");
    std::fs::write(&path, tiny_abr()).unwrap();
    let mut h = with_document(60, 60);
    h.state_mut().picker = Box::new(FixedPicker(path));
    run_command(&mut h, Command::ImportBrushes);
    assert_eq!(h.state().brushes.presets.len(), 2);
    assert_eq!(h.state().brushes.presets[0].settings.size, 45.0);
    let preset = &h.state().brushes.presets[1];
    assert_eq!(preset.folder, "small");
    assert_eq!(
        preset.images.tip.as_ref().unwrap().data,
        vec![0, 128, 255, 255, 128, 0]
    );
    let Some(Dialog::Message { title, lines }) = &h.state().dialog else {
        panic!("the person must be told what was imported");
    };
    assert_eq!(title, "Import Brushes");
    assert!(
        lines[0].starts_with("Added 2 brushes from small"),
        "{lines:?}"
    );

    // Again: the same brushes, not two more.
    h.state_mut().dialog = None;
    run_command(&mut h, Command::ImportBrushes);
    assert_eq!(h.state().brushes.presets.len(), 2);

    // All of them out to another file.
    h.state_mut().dialog = None;
    let out = temp_path("out.abr");
    h.state_mut().picker = Box::new(FixedPicker(out.clone()));
    run_command(&mut h, Command::ExportBrushes);
    let bytes = std::fs::read(&out).unwrap();
    let file = photogon_core::paint::abr::read_abr(&bytes, "x").unwrap();
    assert_eq!(file.brushes.len(), 2);
    assert_eq!(file.brushes[1].folder, "small");
    assert_eq!(file.brushes[0].settings.hardness, 0.7);
}

#[test]
fn a_file_that_is_not_a_brush_file_is_refused_in_words() {
    let path = temp_path("fake.abr");
    std::fs::write(&path, b"definitely not a brush file").unwrap();
    let mut h = with_document(60, 60);
    h.state_mut().picker = Box::new(FixedPicker(path));
    run_command(&mut h, Command::ImportBrushes);
    assert!(h.state().brushes.presets.is_empty());
    let Some(Dialog::Message { lines, .. }) = &h.state().dialog else {
        panic!("a message was expected");
    };
    assert!(lines[0].contains("could not be read"), "{lines:?}");
}

#[test]
fn each_tools_brush_comes_back_with_its_picture_after_a_restart() {
    let dir = fresh_dir("tips");
    let mut h = app_in(&dir);
    choose(&mut h, Tool::Eraser);
    let leaves = h.state().brushes.find("Falling leaves").cloned().unwrap();
    h.state_mut().use_preset(&leaves);
    choose(&mut h, Tool::Brush);
    h.step();
    let grass = h.state().brushes.find("Grass").cloned().unwrap();
    h.state_mut().use_preset(&grass);
    h.step();
    h.state_mut().sync_settings();
    let mut again = app_in(&dir);
    assert_eq!(
        again.state().tools.current,
        Tool::Brush,
        "the last tool used"
    );
    let tip = |h: &common::App| h.state().tools.images.tip.clone().unwrap().data.clone();
    assert_eq!(tip(&again), grass.images.tip.as_ref().unwrap().data);
    choose(&mut again, Tool::Eraser);
    again.step();
    assert_eq!(tip(&again), leaves.images.tip.as_ref().unwrap().data);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tool_preset_brings_its_brush_back() {
    let mut h = with_document(120, 80);
    choose(&mut h, Tool::Brush);
    h.step();
    let stars = h.state().brushes.find("Stars").cloned().unwrap();
    h.state_mut().use_preset(&stars);
    let kept = h.state_mut().capture_tool(Tool::Brush, "Night sky");
    let round = h.state().brushes.find("Round, firm edge").cloned().unwrap();
    h.state_mut().use_preset(&round);
    assert!(h.state().tools.images.tip.is_none());
    assert!(h.state_mut().use_tool_preset(&kept));
    let s = h.state();
    assert_eq!(s.tools.options.brush.size, stars.settings.size);
    assert_eq!(
        s.tools.images.tip.as_ref().unwrap().data,
        stars.images.tip.as_ref().unwrap().data
    );
    assert_eq!(s.brushes.chosen.as_deref(), Some("Stars"));
}
