//! Helpers for the tests of Select and Mask.

#![allow(dead_code, clippy::unwrap_used)]

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::{Document, IRect};

use super::{App, choose, drag, frames, harness, run, settle};

pub const RED: [u8; 4] = [200, 30, 30, 255];
pub const BLUE: [u8; 4] = [40, 90, 220, 255];

/// A 640 × 420 blue picture with a red box from (200, 100) to (440, 320).
/// The column on each side of the box is half red, half blue.
pub fn boxed() -> App {
    let mut h = harness();
    let mut doc = Document::new(640, 420, Some(BLUE));
    let layer = doc.active_layer_mut().unwrap();
    layer.write_canvas8(IRect::new(200, 100, 240, 220), &vec![RED; 240 * 220]);
    let half = [120, 60, 125, 255];
    for x in [199, 440] {
        layer.write_canvas8(IRect::new(x, 100, 1, 220), &vec![half; 220]);
    }
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    h
}

pub fn enter(h: &mut App) {
    run(h, Command::SelectAndMask);
    settle(h);
    assert!(h.state().refining.is_some());
}

pub fn select_box(h: &mut App, a: (f32, f32), b: (f32, f32)) {
    choose(h, Tool::RectSelect);
    drag(h, a, b);
}

pub fn ok(h: &mut App) {
    h.get_by_label("OK").click();
    settle(h);
    assert!(h.state().refining.is_none());
}

pub fn output(h: &mut App, name: &str) {
    h.get_by_role_and_label(Role::ComboBox, "Output To").click();
    frames(h);
    h.get_by_role_and_label(Role::Button, name).click();
    frames(h);
}

pub fn at(h: &App, x: i32, y: i32) -> u8 {
    let doc = &h.state().tab().unwrap().doc;
    doc.selection.as_ref().map_or(0, |s| s.get(x, y))
}
