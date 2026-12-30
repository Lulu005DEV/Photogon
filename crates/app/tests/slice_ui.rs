//! The Slice and Slice Select tools in the app.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, choose, drag, run_command, settle, temp_path, with_document};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::IRect;
use photogon_core::doc::SliceFormat;

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

fn slices(h: &App) -> Vec<(u32, IRect)> {
    let marks = &h.state().tab().unwrap().doc.extras.marks;
    marks.slices.iter().map(|s| (s.id, s.rect)).collect()
}

fn two_slices() -> App {
    let mut h = with_document(100, 80);
    choose(&mut h, Tool::Slice);
    drag(&mut h, (10.0, 10.0), (60.0, 40.0));
    drag(&mut h, (70.0, 50.0), (90.0, 70.0));
    h
}

#[test]
fn dragging_with_the_slice_tool_cuts_a_slice_in_one_step() {
    let mut h = with_document(100, 80);
    let before = steps(&h);
    choose(&mut h, Tool::Slice);
    drag(&mut h, (10.0, 10.0), (60.0, 40.0));
    assert_eq!(slices(&h), vec![(1, IRect::new(10, 10, 50, 30))]);
    assert_eq!(steps(&h), before + 1);
    h.state_mut().tab_mut().unwrap().undo();
    assert!(slices(&h).is_empty());
}

#[test]
fn a_slice_is_kept_inside_the_picture_and_a_click_makes_none() {
    let mut h = with_document(100, 80);
    choose(&mut h, Tool::Slice);
    drag(&mut h, (80.0, 60.0), (95.0, 79.0));
    drag(&mut h, (30.0, 30.0), (30.0, 30.0));
    assert_eq!(slices(&h), vec![(1, IRect::new(80, 60, 15, 19))]);
}

#[test]
fn slice_select_picks_a_slice_and_moves_it_in_one_undo_step() {
    let mut h = two_slices();
    choose(&mut h, Tool::SliceSelect);
    let before = steps(&h);
    drag(&mut h, (30.0, 20.0), (40.0, 25.0));
    assert_eq!(h.state().tools.slicing.selected, Some(1));
    assert_eq!(slices(&h)[0].1, IRect::new(20, 15, 50, 30));
    assert_eq!(slices(&h)[1].1, IRect::new(70, 50, 20, 20));
    assert_eq!(steps(&h), before + 1);
    h.state_mut().tab_mut().unwrap().undo();
    assert_eq!(slices(&h)[0].1, IRect::new(10, 10, 50, 30));
}

#[test]
fn a_slice_cannot_be_moved_off_the_picture() {
    let mut h = two_slices();
    choose(&mut h, Tool::SliceSelect);
    drag(&mut h, (80.0, 60.0), (130.0, 120.0));
    assert_eq!(slices(&h)[1].1, IRect::new(80, 60, 20, 20));
}

#[test]
fn dragging_an_edge_resizes_the_selected_slice() {
    let mut h = two_slices();
    choose(&mut h, Tool::SliceSelect);
    drag(&mut h, (30.0, 20.0), (30.0, 20.0));
    drag(&mut h, (60.0, 25.0), (80.0, 25.0));
    assert_eq!(slices(&h)[0].1, IRect::new(10, 10, 70, 30));
    drag(&mut h, (45.0, 10.0), (45.0, 20.0));
    assert_eq!(slices(&h)[0].1, IRect::new(10, 20, 70, 20));
}

#[test]
fn a_click_on_nothing_selects_nothing_and_changes_nothing() {
    let mut h = two_slices();
    choose(&mut h, Tool::SliceSelect);
    let before = steps(&h);
    drag(&mut h, (30.0, 20.0), (30.0, 20.0));
    assert_eq!(h.state().tools.slicing.selected, Some(1));
    drag(&mut h, (5.0, 75.0), (5.0, 75.0));
    assert_eq!(h.state().tools.slicing.selected, None);
    assert_eq!(steps(&h), before);
}

#[test]
fn delete_removes_the_selected_slice_and_undo_brings_it_back() {
    let mut h = two_slices();
    choose(&mut h, Tool::SliceSelect);
    drag(&mut h, (80.0, 60.0), (80.0, 60.0));
    let layers = h.state().tab().unwrap().doc.layer_count();
    h.key_press(Key::Delete);
    settle(&mut h);
    assert_eq!(h.state().tab().unwrap().doc.layer_count(), layers);
    assert_eq!(slices(&h).len(), 1);
    assert_eq!(slices(&h)[0].0, 1);
    h.state_mut().tab_mut().unwrap().undo();
    assert_eq!(slices(&h).len(), 2);
}

#[test]
fn the_bar_renames_a_slice_and_changes_its_format() {
    let mut h = two_slices();
    choose(&mut h, Tool::SliceSelect);
    drag(&mut h, (30.0, 20.0), (30.0, 20.0));
    h.step();
    h.get_by_label("Slice name").click();
    h.step();
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.step();
    h.get_by_label("Slice name").type_text("Banner");
    h.step();
    h.key_press(Key::Enter);
    settle(&mut h);
    for _ in 0..5 {
        h.step();
    }
    let marks = &h.state().tab().unwrap().doc.extras.marks;
    assert_eq!(marks.slices[0].name, "Banner");
    h.get_by_label("JPEG").click();
    settle(&mut h);
    let marks = &h.state().tab().unwrap().doc.extras.marks;
    assert_eq!(marks.slices[0].format, SliceFormat::Jpeg);
}

#[test]
fn export_slices_writes_one_file_for_each_in_its_own_format() {
    let mut h = with_document(100, 80);
    assert!(!Command::ExportSlices.enabled(h.state()));
    choose(&mut h, Tool::Slice);
    drag(&mut h, (10.0, 10.0), (60.0, 40.0));
    h.state_mut().tools.options.slices.format = SliceFormat::Jpeg;
    drag(&mut h, (70.0, 50.0), (90.0, 70.0));
    assert!(Command::ExportSlices.enabled(h.state()));
    let base = temp_path("cuts.png");
    for file in ["cuts_Slice 1.png", "cuts_Slice 2.jpg"] {
        let _ = std::fs::remove_file(base.with_file_name(file));
    }
    h.state_mut().picker = Box::new(FixedPicker(base.clone()));
    run_command(&mut h, Command::ExportSlices);
    for (file, size) in [
        ("cuts_Slice 1.png", (50, 30)),
        ("cuts_Slice 2.jpg", (20, 20)),
    ] {
        let image =
            image::open(base.with_file_name(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!((image.width(), image.height()), size, "{file}");
    }
}

#[test]
fn the_tools_share_the_c_key_with_the_crops() {
    let mut h = with_document(20, 20);
    choose(&mut h, Tool::PerspectiveCrop);
    h.state_mut().tools.press(Key::C, true);
    assert_eq!(h.state().tools.current, Tool::Slice);
    h.state_mut().tools.press(Key::C, true);
    assert_eq!(h.state().tools.current, Tool::SliceSelect);
}
