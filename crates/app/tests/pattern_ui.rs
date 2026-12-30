//! Patterns: the bucket, the Pattern Stamp and the Patterns panel.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::{App, choose, drag, pixel, run_command, settle, temp_path, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::patterns::PatternChoice;
use photogon::settings::Config;
use photogon::tools::Tool;
use photogon_core::fill::Builtin;

fn tile_at(x: i32, y: i32) -> [u8; 4] {
    let t = Builtin::Checker.pattern();
    t.pixels[(y.rem_euclid(16) as usize) * 16 + x.rem_euclid(16) as usize]
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

#[test]
fn the_bucket_pours_the_chosen_pattern_as_one_undo_step() {
    let mut h = with_document(64, 64);
    h.state_mut().tools.options.fill_pattern = true;
    h.state_mut().tools.options.pattern = PatternChoice::Builtin(Builtin::Checker);
    choose(&mut h, Tool::Fill);
    drag(&mut h, (10.0, 10.0), (10.0, 10.0));
    assert_eq!(steps(&h), 1);
    assert_eq!(pixel(&h, 3, 3), tile_at(3, 3));
    assert_eq!(pixel(&h, 12, 3), tile_at(12, 3));
    assert_ne!(
        pixel(&h, 3, 3),
        pixel(&h, 12, 3),
        "two squares of the checkerboard"
    );
    assert_eq!(
        h.state().tab().unwrap().doc.extras.patterns.len(),
        1,
        "stored in the document"
    );
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 3, 3), [255; 4]);
}

#[test]
fn the_pattern_stamp_paints_only_under_the_brush() {
    let mut h = with_document(80, 60);
    h.state_mut().tools.options.pattern = PatternChoice::Builtin(Builtin::Checker);
    h.state_mut().tools.options.pattern_brush.size = 20.0;
    h.state_mut().tools.options.pattern_brush.hardness = 1.0;
    choose(&mut h, Tool::PatternStamp);
    drag(&mut h, (20.0, 30.0), (60.0, 30.0));
    assert_eq!(pixel(&h, 40, 30), tile_at(40, 30));
    assert_eq!(pixel(&h, 41, 30), tile_at(41, 30));
    assert_eq!(pixel(&h, 40, 5), [255; 4], "outside the stroke");
    assert_eq!(steps(&h), 1);
}

#[test]
fn an_unaligned_stamp_starts_the_pattern_where_the_stroke_starts() {
    let mut h = with_document(80, 60);
    h.state_mut().tools.options.pattern = PatternChoice::Builtin(Builtin::Checker);
    h.state_mut().tools.options.pattern_aligned = false;
    h.state_mut().tools.options.pattern_brush.size = 20.0;
    h.state_mut().tools.options.pattern_brush.hardness = 1.0;
    choose(&mut h, Tool::PatternStamp);
    drag(&mut h, (20.0, 30.0), (40.0, 30.0));
    assert_eq!(
        pixel(&h, 20, 30),
        tile_at(0, 0),
        "the first pixel is the tile's first"
    );
    assert_ne!(
        tile_at(20, 30),
        tile_at(0, 0),
        "which a canvas-aligned stamp would not give"
    );
}

fn app_in(dir: &Path) -> App {
    let config = Config::in_dir(dir);
    let mut h: App = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1360.0, 2200.0))
        .with_step_dt(1.0 / 60.0)
        .build_eframe(move |cc| photogon::PhotogonApp::with_config(&cc.egui_ctx, Some(config)));
    h.state_mut()
        .new_untitled(photogon_core::Document::new(64, 64, Some([255; 4])));
    settle(&mut h);
    h
}

#[test]
fn you_can_draw_a_tile_add_it_to_the_library_and_use_it_in_any_document() {
    let dir = temp_path("patterns");
    let _ = std::fs::remove_dir_all(&dir);
    let mut h = app_in(&dir);
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Patterns);
    for _ in 0..25 {
        h.step();
    }
    h.get_by_label("Draw a new tile").click();
    settle(&mut h);
    assert_eq!(h.state().tabs.len(), 2);
    assert_eq!(h.state().tools.current, Tool::Pencil);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height), (32, 32));
    h.state_mut().tools.options.pencil.size = 4.0;
    drag(&mut h, (4.0, 16.0), (28.0, 16.0));
    h.state_mut().patterns.name = "Stripe".into();
    h.step();
    h.get_by_label("Add to library").click();
    settle(&mut h);
    assert_eq!(h.state().patterns.saved.len(), 1);
    assert_eq!(
        h.state().tools.options.pattern,
        PatternChoice::Saved("Stripe".into())
    );
    assert!(dir.join("patterns/stripe.png").exists(), "kept on disk");

    // It is there in a new run, and in a different document.
    let mut second = app_in(&dir);
    assert_eq!(second.state().patterns.saved[0].name, "Stripe");
    second.state_mut().tools.options.fill_pattern = true;
    second.state_mut().tools.options.pattern = PatternChoice::Saved("Stripe".into());
    choose(&mut second, Tool::Fill);
    drag(&mut second, (5.0, 5.0), (5.0, 5.0));
    assert_eq!(
        pixel(&second, 10, 16),
        [0, 0, 0, 255],
        "the drawn line repeats"
    );
    assert_eq!(pixel(&second, 10, 16 + 32), [0, 0, 0, 255]);
    assert_eq!(pixel(&second, 10, 8), [255; 4]);

    h.get_by_label("Delete pattern").click();
    h.step();
    assert!(h.state().patterns.saved.is_empty());
    assert!(!dir.join("patterns/stripe.png").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_bucket_bar_offers_a_pattern_choice_only_when_asked() {
    let mut h = with_document(40, 40);
    choose(&mut h, Tool::Fill);
    assert!(h.query_by_label("Pattern").is_some(), "the checkbox");
    assert!(h.query_all_by_label("Scale").count() == 0);
    h.state_mut().tools.options.fill_pattern = true;
    h.step();
    h.step();
    assert!(h.query_all_by_label("Scale").count() > 0);
    assert!(h.query_all_by_label("Mode").count() > 0);
}
