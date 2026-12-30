//! Adjustments and filters through the UI.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, settle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;

fn run(h: &mut App, command: Command) {
    let ctx = h.ctx.clone();
    h.state_mut().run(&ctx, command);
    settle(h);
}

fn press(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

/// A white canvas whose left half is black.
fn split() -> App {
    let mut h = with_document(100, 100);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (0.0, 0.0), (50.0, 100.0));
    run(&mut h, Command::FillForeground);
    run(&mut h, Command::Deselect);
    assert_eq!(pixel(&h, 10, 50), [0, 0, 0, 255]);
    assert_eq!(pixel(&h, 90, 50), [255; 4]);
    h
}

#[test]
fn invert_applies_at_once_and_undoes() {
    let mut h = split();
    h.key_press_modifiers(Modifiers::COMMAND, Key::I);
    settle(&mut h);
    assert_eq!(pixel(&h, 10, 50), [255; 4]);
    run(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 10, 50), [0, 0, 0, 255]);
}

#[test]
fn blur_previews_then_cancels_or_commits() {
    let mut h = split();
    run(&mut h, Command::GaussianBlur);
    assert_ne!(pixel(&h, 49, 50), [0, 0, 0, 255], "preview on canvas");
    assert!(!Command::Save.enabled(h.state()));
    press(&mut h, "Cancel");
    assert!(h.state().dialog.is_none());
    assert_eq!(pixel(&h, 49, 50), [0, 0, 0, 255]);

    run(&mut h, Command::GaussianBlur);
    press(&mut h, "OK");
    let blurred = pixel(&h, 49, 50);
    assert_ne!(blurred, [0, 0, 0, 255]);
    run(&mut h, Command::LastFilter);
    assert_ne!(pixel(&h, 49, 50), blurred, "repeat blurs again");
    run(&mut h, Command::Undo);
    run(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 49, 50), [0, 0, 0, 255]);
}

#[test]
fn escape_abandons_an_effect_and_the_preview_box_hides_it() {
    let mut h = split();
    run(&mut h, Command::Threshold);
    run(&mut h, Command::Threshold);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().dialog.is_none() && h.state().preview.is_none());

    run(&mut h, Command::Mosaic);
    press(&mut h, "Preview");
    assert_eq!(pixel(&h, 10, 50), [0, 0, 0, 255]);
    press(&mut h, "Cancel");
}

#[test]
fn curves_edits_by_dragging_the_graph() {
    let mut h = split();
    run(&mut h, Command::Curves);
    let graph = h.get_by_label("Curve").rect();
    // Pull the black end of the curve up to mid grey.
    let from = graph.left_bottom() + egui::vec2(1.0, -1.0);
    let to = egui::pos2(from.x, graph.center().y);
    h.hover_at(from);
    h.step();
    common::button(&mut h, from, true);
    h.step();
    h.hover_at(to);
    h.step();
    common::button(&mut h, to, false);
    settle(&mut h);
    let grey = pixel(&h, 10, 50)[0];
    assert!((110..=145).contains(&grey), "previewed gray {grey}");
    press(&mut h, "OK");
    assert_eq!(pixel(&h, 10, 50)[0], grey);
}

#[test]
fn effects_need_a_pixel_layer() {
    let mut h = with_document(100, 100);
    choose(&mut h, Tool::Rectangle);
    drag(&mut h, (10.0, 10.0), (60.0, 60.0));
    // A shape has no pixels of its own: the effect asks to rasterize it.
    for (command, smart) in [(Command::GaussianBlur, true), (Command::Levels, false)] {
        common::run_command(&mut h, command);
        assert!(h.query_by_label("Rasterize").is_some());
        let offered = h.query_by_label("Convert to Smart Object").is_some();
        assert_eq!(offered, smart, "{command:?}");
        press(&mut h, "Cancel");
    }
    // A group has nothing to rasterize.
    common::run_command(&mut h, Command::NewGroup);
    assert!(!Command::GaussianBlur.enabled(h.state()));
}
