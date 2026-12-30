//! Panes beside the canvas, extra windows and tabs in windows of their own.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, drag_screen, frames, run_command, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::workspace::windows::Other;
use photogon_core::Document;

/// Two pictures: "A" (100 × 80) in front of "B" (60 × 60).
fn two_pictures() -> App {
    let mut h = with_document(60, 60);
    h.state_mut().tabs[0].name = "B".into();
    h.state_mut()
        .new_untitled(Document::new(100, 80, Some([255; 4])));
    h.state_mut().tabs[1].name = "A".into();
    settle(&mut h);
    frames(&mut h);
    h
}

#[test]
fn tiling_puts_the_other_picture_beside_this_one_and_clicking_it_takes_over() {
    let mut h = two_pictures();
    assert!(!Command::SinglePane.enabled(h.state()));
    run_command(&mut h, Command::TileSideBySide);
    frames(&mut h);
    let split = h.state().workspace.windows.split.as_ref().unwrap();
    let other = h.state().tabs[0].id;
    assert_eq!(split.other, Other::Tab(other));
    assert!(
        h.query_by_label("B view").is_some(),
        "the second pane is there"
    );
    assert!(
        h.state().tabs[0].cache.tile_count() > 0,
        "the other picture is drawn, not just placed"
    );
    h.get_by_label("B view").click();
    frames(&mut h);
    assert_eq!(h.state().current, 0, "B is in front now");
    let split = h.state().workspace.windows.split.as_ref().unwrap();
    assert_eq!(
        split.other,
        Other::Tab(h.state().tabs[1].id),
        "and A took its place"
    );
    assert!(h.query_by_label("A view").is_some());
}

#[test]
fn tiling_needs_a_second_picture_and_a_closed_one_ends_the_split() {
    let h = with_document(40, 40);
    assert!(!Command::TileSideBySide.enabled(h.state()));
    let mut h = two_pictures();
    run_command(&mut h, Command::TileStacked);
    frames(&mut h);
    assert!(
        !h.state()
            .workspace
            .windows
            .split
            .as_ref()
            .unwrap()
            .side_by_side
    );
    h.state_mut().close_tab(0);
    frames(&mut h);
    assert!(h.state().workspace.windows.split.is_none());
}

#[test]
fn a_second_view_of_one_picture_has_its_own_zoom_and_goes_when_asked() {
    let mut h = two_pictures();
    run_command(&mut h, Command::SecondView);
    frames(&mut h);
    settle(&mut h);
    frames(&mut h);
    assert!(h.query_by_label("A view").is_some());
    let s = h.state().workspace.windows.split.as_ref().unwrap();
    assert_eq!(s.other, Other::Mirror);
    assert!(s.cache.tile_count() > 0, "the second view was drawn");
    h.state_mut()
        .workspace
        .windows
        .split
        .as_mut()
        .unwrap()
        .view
        .zoom = 3.0;
    frames(&mut h);
    assert!(
        (h.state().tab().unwrap().view.zoom - 3.0).abs() > 0.1,
        "the front zoom is its own"
    );
    h.state_mut()
        .tab_mut()
        .unwrap()
        .edit("Select", photogon_core::select::select_all);
    frames(&mut h);
    settle(&mut h);
    run_command(&mut h, Command::SinglePane);
    assert!(h.state().workspace.windows.split.is_none());
}

#[test]
fn a_second_view_ends_when_another_picture_comes_to_the_front() {
    let mut h = two_pictures();
    run_command(&mut h, Command::SecondView);
    frames(&mut h);
    h.state_mut().switch_to(0);
    frames(&mut h);
    assert!(h.state().workspace.windows.split.is_none());
}

#[test]
fn rulers_step_aside_while_there_are_two_panes() {
    let mut h = two_pictures();
    run_command(&mut h, Command::ViewRulers);
    frames(&mut h);
    assert!(
        h.query_by_label("Horizontal ruler").is_some(),
        "rulers are on"
    );
    run_command(&mut h, Command::SecondView);
    frames(&mut h);
    assert!(h.query_by_label("Horizontal ruler").is_none());
}

#[test]
fn a_tab_can_go_to_its_own_window_and_come_back() {
    let mut h = two_pictures();
    run_command(&mut h, Command::TabToWindow);
    frames(&mut h);
    assert!(h.state().tabs[1].detached);
    assert!(
        h.query_by_label_contains("is open in its own window")
            .is_some(),
        "the main window says where it went"
    );
    assert!(
        h.query_by_label_contains("(own window)").is_some(),
        "and so does the tab"
    );
    assert!(!Command::TabToWindow.enabled(h.state()));
    assert!(h.query_by_label("Bring Back").is_some(), "with a way back");
    // (An embedded stand-in for the other window covers the button here, so
    // the command is run directly.)
    run_command(&mut h, Command::TabToMain);
    frames(&mut h);
    assert!(!h.state().tabs[1].detached);
    assert!(
        h.query_by_label_contains("is open in its own window")
            .is_none()
    );
}

#[test]
fn dragging_a_tab_well_away_from_the_strip_opens_it_in_its_own_window() {
    let mut h = two_pictures();
    let at = h.get_by_label_contains("A @ ").rect().center();
    drag_screen(&mut h, at, at + egui::vec2(0.0, 200.0));
    frames(&mut h);
    assert!(h.state().tabs[1].detached, "pulled out");
    // A small drag only reorders.
    let mut h = two_pictures();
    let at = h.get_by_label_contains("A @ ").rect().center();
    drag_screen(&mut h, at, at + egui::vec2(0.0, 10.0));
    assert!(!h.state().tabs[1].detached);
}

#[test]
fn an_extra_window_follows_a_picture_and_goes_with_it() {
    let mut h = two_pictures();
    run_command(&mut h, Command::NewViewWindow);
    frames(&mut h);
    settle(&mut h);
    frames(&mut h);
    let w = &h.state().workspace.windows.views;
    assert_eq!(w.len(), 1);
    assert!(w[0].cache.tile_count() > 0, "it shows the picture");
    h.state_mut().close_tab(1);
    frames(&mut h);
    assert!(
        h.state().workspace.windows.views.is_empty(),
        "closing the picture closes its windows"
    );
}

#[test]
fn a_tab_in_its_own_window_is_still_asked_about_when_closing() {
    let mut h = two_pictures();
    h.state_mut()
        .tab_mut()
        .unwrap()
        .edit("Select", photogon_core::select::select_all);
    run_command(&mut h, Command::TabToWindow);
    frames(&mut h);
    let id = h.state().tabs[1].id;
    h.state_mut().request_close(1);
    frames(&mut h);
    assert!(
        matches!(h.state().dialog, Some(photogon::dialogs::Dialog::ConfirmClose { tab }) if tab == id),
        "unsaved work is still asked about"
    );
}
