//! A panel chosen in the Window menu or the command search has to come into
//! view, even when the column it joins is longer than the screen.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, frames, settle, with_document};
use egui_kittest::kittest::Queryable;

const SCREEN_HEIGHT: f32 = 860.0;

fn button_is_on_screen(h: &App, label: &str) -> bool {
    let rect = h.get_by_label(label).rect();
    rect.min.y >= 0.0 && rect.max.y <= SCREEN_HEIGHT
}

#[test]
fn a_panel_picked_in_the_window_menu_is_scrolled_into_view() {
    let mut h = with_document(60, 40);
    settle(&mut h);
    h.get_by_label("Window").click();
    frames(&mut h);
    // The menu is longer than this window, so its foot has to be scrolled to.
    h.get_by_label_contains("Timeline (basic)").scroll_to_me();
    frames(&mut h);
    h.get_by_label_contains("Timeline (basic)").click();
    settle(&mut h);
    frames(&mut h);
    frames(&mut h);
    assert!(
        button_is_on_screen(&h, "New Frame"),
        "the Timeline opened below the bottom of the screen"
    );
}

#[test]
fn a_panel_asked_for_by_a_command_is_scrolled_into_view() {
    let mut h = with_document(60, 40);
    settle(&mut h);
    // What the command search, and every command that needs a panel, does.
    photogon::panels::reveal::request(&h.ctx, "Timeline (basic)");
    settle(&mut h);
    frames(&mut h);
    frames(&mut h);
    assert!(
        button_is_on_screen(&h, "New Frame"),
        "the Timeline opened below the bottom of the screen"
    );
}
