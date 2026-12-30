//! The 0.2 Select menu: Grow, Similar, Smooth, Border, Transform Selection,
//! Color Range, Focus Area, Select and Mask, Subject, Sky, Remove Background.

#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{App, choose, drag, harness, run_command, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::{Dialog, TransformSelDialog};
use photogon::tools::Tool;
use photogon_core::{Document, IRect, select};

fn selected(h: &App, x: i32, y: i32) -> u8 {
    let doc = &h.state().tab().unwrap().doc;
    doc.selection.as_ref().map_or(0, |s| s.get(x, y))
}

fn bounds(h: &App) -> Option<(i32, i32, i32, i32)> {
    let doc = &h.state().tab().unwrap().doc;
    select::bounds(doc).map(|r| (r.x, r.y, r.w, r.h))
}

fn ok(h: &mut App) {
    h.get_by_label("OK").click();
    settle(h);
}

/// Opens Select and Mask with this Radius and a little smoothing.
fn refine(h: &mut App, radius: f32) {
    run_command(h, Command::SelectAndMask);
    settle(h);
    let session = h.state_mut().refining.as_mut().unwrap();
    (session.prefs.radius, session.prefs.smooth) = (radius, 2.0);
    session.changed();
    settle(h);
}

/// White picture, red square 60 to 140 on a layer of its own.
fn red_square() -> App {
    let mut h = with_document(200, 200);
    run_command(&mut h, Command::NewLayer);
    h.state_mut().foreground = [220, 30, 30, 255];
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (60.0, 60.0), (140.0, 140.0));
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::Deselect);
    h
}

/// The picture as one layer: the left 100 columns red, the rest white.
fn halves() -> App {
    let mut h = harness();
    let mut doc = Document::new(200, 100, Some([255; 4]));
    let id = doc.active.unwrap();
    doc.layer_mut(id).unwrap().write_canvas8(
        IRect::new(0, 0, 100, 100),
        &vec![[220, 30, 30, 255]; 10_000],
    );
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    h
}

fn select_box(h: &mut App, from: (f32, f32), to: (f32, f32)) {
    choose(h, Tool::RectSelect);
    drag(h, from, to);
}

#[test]
fn grow_adds_one_ring_of_the_same_colour_each_time() {
    let mut h = red_square();
    select_box(&mut h, (90.0, 90.0), (100.0, 100.0));
    run_command(&mut h, Command::SelectGrow);
    assert_eq!((selected(&h, 89, 95), selected(&h, 70, 70)), (255, 0));
    for _ in 0..40 {
        run_command(&mut h, Command::SelectGrow);
    }
    assert_eq!(selected(&h, 70, 70), 255);
    assert_eq!(selected(&h, 30, 30), 0, "stops at the white");
}

#[test]
fn similar_finds_the_colour_everywhere() {
    let mut h = halves();
    select_box(&mut h, (10.0, 10.0), (20.0, 20.0));
    run_command(&mut h, Command::SelectSimilar);
    assert_eq!(selected(&h, 80, 80), 255);
    assert_eq!(selected(&h, 150, 50), 0);
}

#[test]
fn border_makes_a_ring_and_smooth_rounds_a_corner() {
    let mut h = red_square();
    select_box(&mut h, (60.0, 60.0), (140.0, 140.0));
    run_command(&mut h, Command::SelectSmooth);
    assert!(matches!(h.state().dialog, Some(Dialog::Amount(_))));
    ok(&mut h);
    assert!(selected(&h, 100, 100) == 255 && selected(&h, 60, 60) < 255);
    run_command(&mut h, Command::SelectBorder);
    ok(&mut h);
    assert_eq!(selected(&h, 100, 100), 0, "the middle is gone");
    assert!(selected(&h, 100, 61) > 0, "the edge remains");
}

#[test]
fn transform_selection_scales_about_its_centre() {
    let mut h = red_square();
    select_box(&mut h, (60.0, 60.0), (140.0, 140.0));
    run_command(&mut h, Command::TransformSelection);
    h.state_mut().dialog = Some(Dialog::TransformSel(TransformSelDialog {
        width: 50.0,
        height: 50.0,
        dx: 10.0,
        ..TransformSelDialog::default()
    }));
    h.step();
    ok(&mut h);
    let (x, y, w, hgt) = bounds(&h).unwrap();
    assert!((x - 90).abs() <= 1 && (y - 80).abs() <= 1, "{x},{y}");
    assert!((w - 40).abs() <= 1 && (hgt - 40).abs() <= 1, "{w} x {hgt}");
    run_command(&mut h, Command::Undo);
    assert_eq!(bounds(&h), Some((60, 60, 80, 80)));
}

#[test]
fn reselect_brings_back_the_last_selection() {
    let mut h = red_square();
    select_box(&mut h, (60.0, 60.0), (140.0, 140.0));
    run_command(&mut h, Command::Deselect);
    assert_eq!(bounds(&h), None);
    run_command(&mut h, Command::Reselect);
    assert_eq!(bounds(&h), Some((60, 60, 80, 80)));
}

#[test]
fn color_range_selects_the_chosen_hue() {
    let mut h = halves();
    run_command(&mut h, Command::ColourRange);
    assert!(matches!(h.state().dialog, Some(Dialog::Range(_))));
    settle(&mut h);
    h.get_by_label("Range").click();
    settle(&mut h);
    h.get_by_label("Reds").click();
    settle(&mut h);
    ok(&mut h);
    assert_eq!(selected(&h, 50, 50), 255);
    assert_eq!(selected(&h, 150, 50), 0);
}

#[test]
fn color_range_starts_from_the_foreground_color() {
    let mut h = halves();
    h.state_mut().foreground = [220, 30, 30, 255];
    run_command(&mut h, Command::ColourRange);
    h.step();
    ok(&mut h);
    assert_eq!(selected(&h, 50, 50), 255);
    assert_eq!(selected(&h, 150, 50), 0);
}

#[test]
fn color_range_that_finds_nothing_changes_nothing() {
    let mut h = halves();
    run_command(&mut h, Command::ColourRange);
    h.step();
    ok(&mut h);
    assert_eq!(bounds(&h), None);
    assert!(
        h.state().status.contains("no pixels"),
        "{}",
        h.state().status
    );
}

#[test]
fn select_and_mask_pulls_a_rough_edge_onto_the_real_one() {
    let mut h = red_square();
    // Four pixels too wide, within a radius of 8 pixels.
    select_box(&mut h, (56.0, 56.0), (144.0, 144.0));
    // Pixels 56 to 59 are white but selected.
    let white_held = |h: &App| (56..60).filter(|&x| selected(h, x, 100) > 127).count();
    assert_eq!(white_held(&h), 4, "rough selection holds white");
    refine(&mut h, 8.0);
    ok(&mut h);
    assert_eq!(selected(&h, 100, 100), 255);
    assert!(white_held(&h) <= 2, "{}", white_held(&h));
}

#[test]
fn select_and_mask_does_not_move_an_edge_far_outside_its_radius() {
    let mut h = red_square();
    // Twenty pixels too wide: farther than the band that is re-fitted.
    select_box(&mut h, (40.0, 40.0), (160.0, 160.0));
    refine(&mut h, 8.0);
    ok(&mut h);
    assert!(
        selected(&h, 45, 100) > 200,
        "the far edge stays where it was"
    );
}

#[test]
fn select_and_mask_can_make_a_layer_mask() {
    let mut h = red_square();
    select_box(&mut h, (56.0, 56.0), (144.0, 144.0));
    refine(&mut h, 8.0);
    let combo = egui::accesskit::Role::ComboBox;
    h.get_by_role_and_label(combo, "Output To").click();
    settle(&mut h);
    h.get_by_label("Layer Mask").click();
    settle(&mut h);
    ok(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    let mask = doc.active_layer().unwrap().mask.as_ref().unwrap();
    assert_eq!((mask.get(100, 100), mask.get(10, 10)), (255, 0));
}
