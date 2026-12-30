//! The Paths panel: rename, copy, flip, scale and save as a custom shape.

#![allow(clippy::unwrap_used)]

mod common;

use common::{choose, open_paths_panel, paths, steps, triangle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use photogon::commands::Command;
use photogon::tools::{Tool, path_actions as actions};

#[test]
fn the_paths_panel_renames_duplicates_and_flips_a_path() {
    let mut h = with_document(300, 240);
    triangle(&mut h, (20.0, 20.0), (100.0, 20.0), (60.0, 100.0));
    open_paths_panel(&mut h);
    assert!(paths(&h)[0].work, "drawn with no path chosen");
    let row = h.get_by_label("Work Path").rect().center();
    common::mouse::double_click(&mut h, row);
    h.run_steps(3);
    assert_eq!(h.get_by_label("Name").value().as_deref(), Some("Path 1"));
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    h.get_by_label("Name").type_text("Badge");
    h.key_press(Key::Enter);
    h.run_steps(5);
    assert_eq!(paths(&h)[0].name, "Badge");
    assert!(!paths(&h)[0].work, "saved");

    actions::duplicate(h.state_mut());
    h.run_steps(5);
    assert_eq!(paths(&h).len(), 2);
    assert_eq!(paths(&h)[1].name, "Badge copy");

    let before = steps(&h);
    h.get_by_label("Transform by numbers").click();
    h.run_steps(20);
    h.get_by_label("Flip horizontal").scroll_to_me();
    h.get_by_label("Flip horizontal").click();
    h.run_steps(5);
    let all = paths(&h);
    // The copy was current, so the copy turned around its own middle.
    let xs: Vec<f32> = all[1].subpaths[0]
        .anchors
        .iter()
        .map(|a| a.point[0])
        .collect();
    assert!(
        (xs[0] - 100.0).abs() < 0.5 && (xs[1] - 20.0).abs() < 0.5,
        "{xs:?}"
    );
    assert!((all[0].subpaths[0].anchors[0].point[0] - 20.0).abs() < 0.5);
    assert_eq!(steps(&h), before + 1);
}

#[test]
fn the_paths_panel_scales_and_moves_by_number() {
    let mut h = with_document(300, 240);
    triangle(&mut h, (20.0, 20.0), (100.0, 20.0), (60.0, 100.0));
    open_paths_panel(&mut h);
    h.get_by_label("Transform by numbers").click();
    h.run_steps(20);
    let scale = h.get_by_label("Scale");
    scale.scroll_to_me();
    scale.click();
    h.run();
    let edit = h.get_by_label("Scale");
    edit.focus();
    edit.type_text("200");
    h.key_press(Key::Enter);
    h.run_steps(3);
    h.get_by_label("Apply").scroll_to_me();
    h.get_by_label("Apply").click();
    h.run_steps(5);
    let all = paths(&h);
    let a = &all[0].subpaths[0].anchors;
    // Doubled about the middle of the points: 80 wide became 160.
    assert!(
        ((a[1].point[0] - a[0].point[0]) - 160.0).abs() < 1.0,
        "{a:?}"
    );
}

#[test]
fn save_as_custom_shape_adds_the_path_to_the_library() {
    let mut h = with_document(300, 240);
    triangle(&mut h, (20.0, 20.0), (100.0, 20.0), (60.0, 100.0));
    assert!(Command::DefineCustomShape.enabled(h.state()));
    open_paths_panel(&mut h);
    h.get_by_label("Save as custom shape").scroll_to_me();
    h.get_by_label("Save as custom shape").click();
    h.run_steps(5);
    h.get_by_label("OK").click();
    h.run_steps(5);
    assert!(h.state().shapes.find("Shape 1").is_some());
    assert_eq!(h.state().tools.options.shape.custom, "Shape 1");

    // The shape bar can remove a shape that was saved, and keeps the ones
    // that come with the app.
    choose(&mut h, Tool::CustomShape);
    h.run();
    h.get_by_label("Delete shape").click();
    h.run();
    assert!(h.state().shapes.find("Shape 1").is_none());
    assert!(h.state().shapes.find("Heart").is_some());
    let button = h.get_by_label("Delete shape");
    assert!(
        button.accesskit_node().is_disabled(),
        "a shape that comes with the app cannot be deleted"
    );
}
