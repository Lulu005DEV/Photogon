//! The tool strip: groups with flyouts, Edit Toolbar and the colour swatches.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, frames, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;

fn current(h: &App) -> Tool {
    h.state().tools.current
}

fn press(h: &mut App, key: Key, modifiers: Modifiers) {
    h.key_press_modifiers(modifiers, key);
    frames(h);
}

#[test]
fn a_group_shows_one_tool_and_its_flyout_lists_the_others() {
    let mut h = with_document(100, 100);
    frames(&mut h);
    assert!(h.query_by_label("Rectangular Marquee Tool (M)").is_some());
    assert!(h.query_by_label("Elliptical Marquee Tool (M)").is_none());
    h.get_by_label("Rectangular Marquee Tool (M)")
        .click_secondary();
    frames(&mut h);
    h.get_by_label("Elliptical Marquee M").click();
    frames(&mut h);
    assert_eq!(current(&h), Tool::EllipseSelect);
    assert!(
        h.query_by_label("Elliptical Marquee Tool (M)").is_some(),
        "the strip now shows the tool you picked"
    );
    assert!(h.query_by_label("Rectangular Marquee Tool (M)").is_none());
}

/// The mark in the corner is there only while groups do not open by themselves.
fn without_hover() -> App {
    let mut h = with_document(100, 100);
    h.state_mut().settings.look.hover_groups = false;
    h
}

#[test]
fn the_corner_mark_opens_the_same_flyout() {
    let mut h = without_hover();
    frames(&mut h);
    h.get_by_label("More W tools").click();
    frames(&mut h);
    h.get_by_label("Magic Wand W").click();
    frames(&mut h);
    assert_eq!(current(&h), Tool::Wand);
}

#[test]
fn a_single_tool_has_no_flyout_mark() {
    let mut h = without_hover();
    frames(&mut h);
    assert!(h.query_by_label("More K tools").is_none(), "Frame is alone");
    assert!(h.query_by_label("More M tools").is_some());
}

#[test]
fn the_letter_keys_still_pick_and_cycle_and_the_strip_follows() {
    let mut h = with_document(100, 100);
    frames(&mut h);
    press(&mut h, Key::L, Modifiers::NONE);
    assert_eq!(current(&h), Tool::Lasso);
    assert!(h.query_by_label("Lasso Tool (L)").is_some());
    press(&mut h, Key::L, Modifiers::SHIFT);
    assert_eq!(current(&h), Tool::PolyLasso);
    assert!(h.query_by_label("Polygonal Lasso Tool (L)").is_some());
    // Away and back: the group remembers the one used last.
    press(&mut h, Key::V, Modifiers::NONE);
    assert!(h.query_by_label("Polygonal Lasso Tool (L)").is_some());
}

fn open_edit_toolbar(h: &mut App) {
    h.get_by_label("Window").click();
    frames(h);
    h.get_by_label("Edit Toolbar…").click();
    frames(h);
}

#[test]
fn a_tool_taken_off_the_strip_waits_under_extra_tools() {
    let mut h = without_hover();
    frames(&mut h);
    open_edit_toolbar(&mut h);
    h.get_by_label("Elliptical Marquee").click();
    frames(&mut h);
    h.get_by_role_and_label(egui::Role::Button, "Done").click();
    frames(&mut h);
    assert!(h.state().settings.toolbar.is_hidden("Elliptical Marquee"));
    h.get_by_label("More M tools").click();
    frames(&mut h);
    assert!(
        h.query_by_label("Elliptical Marquee M").is_none(),
        "gone from the flyout"
    );
    h.key_press(Key::Escape);
    frames(&mut h);
    h.get_by_label("Extra Tools").click();
    frames(&mut h);
    h.get_by_label("Elliptical Marquee M").click();
    frames(&mut h);
    assert_eq!(current(&h), Tool::EllipseSelect);
    // The strip still shows a face for the group while the tool in use is hidden.
    assert!(h.query_by_label("Rectangular Marquee Tool (M)").is_some());
}

#[test]
fn hiding_the_face_of_a_group_shows_the_next_tool_in_its_place() {
    let mut h = with_document(100, 100);
    frames(&mut h);
    open_edit_toolbar(&mut h);
    h.get_by_label("Rectangular Marquee").click();
    frames(&mut h);
    h.get_by_role_and_label(egui::Role::Button, "Done").click();
    frames(&mut h);
    assert!(h.query_by_label("Rectangular Marquee Tool (M)").is_none());
    assert!(h.query_by_label("Elliptical Marquee Tool (M)").is_some());
}

#[test]
fn cancel_puts_the_toolbar_back_and_reset_clears_the_choices() {
    let mut h = with_document(100, 100);
    frames(&mut h);
    open_edit_toolbar(&mut h);
    h.get_by_label("Elliptical Marquee").click();
    frames(&mut h);
    assert!(h.state().settings.toolbar.is_hidden("Elliptical Marquee"));
    h.get_by_role_and_label(egui::Role::Button, "Cancel")
        .click();
    frames(&mut h);
    assert!(!h.state().settings.toolbar.is_hidden("Elliptical Marquee"));
    open_edit_toolbar(&mut h);
    h.get_by_label("One column").click();
    frames(&mut h);
    assert!(h.state().settings.toolbar.one_column);
    h.get_by_role_and_label(egui::Role::Button, "Reset Toolbar")
        .click();
    frames(&mut h);
    assert!(!h.state().settings.toolbar.one_column);
    assert!(h.state().settings.toolbar.hidden.is_empty());
}

#[test]
fn one_column_puts_the_buttons_in_a_line() {
    let mut h = with_document(100, 100);
    frames(&mut h);
    let two = h.get_by_label("Rectangular Marquee Tool (M)").rect().left();
    h.state_mut().settings.toolbar.one_column = true;
    frames(&mut h);
    let one = h.get_by_label("Rectangular Marquee Tool (M)").rect().left();
    let move_x = h.get_by_label("Move Tool (V)").rect().left();
    assert_eq!(one, move_x, "one column");
    assert!(two > move_x - 1.0);
}

#[test]
fn groups_can_be_moved_in_the_dialog() {
    let mut h = with_document(100, 100);
    frames(&mut h);
    let before = h.get_by_label("Rectangular Marquee Tool (M)").rect().top();
    open_edit_toolbar(&mut h);
    h.get_by_label("Move group V down").click();
    frames(&mut h);
    h.get_by_role_and_label(egui::Role::Button, "Done").click();
    frames(&mut h);
    let after = h.get_by_label("Move Tool (V)").rect();
    let marquee = h.get_by_label("Rectangular Marquee Tool (M)").rect();
    assert!(marquee.left() < after.left() || marquee.top() <= after.top());
    assert!(marquee.top() <= before + 1.0);
}

#[test]
fn the_swatches_swap_reset_and_hold_the_colours() {
    let mut h = with_document(100, 100);
    frames(&mut h);
    h.state_mut().foreground = [200, 10, 10, 255];
    frames(&mut h);
    h.get_by_label("Swap foreground and background (X)").click();
    frames(&mut h);
    assert_eq!(h.state().background, [200, 10, 10, 255]);
    assert_eq!(h.state().foreground, [255, 255, 255, 255]);
    h.get_by_label("Default foreground and background (D)")
        .click();
    frames(&mut h);
    assert_eq!(h.state().foreground, [0, 0, 0, 255]);
    assert_eq!(h.state().background, [255, 255, 255, 255]);
    h.get_by_label("Foreground color").click();
    frames(&mut h);
    assert_eq!(
        h.state().foreground,
        [0, 0, 0, 255],
        "opening the picker changes nothing"
    );
}
