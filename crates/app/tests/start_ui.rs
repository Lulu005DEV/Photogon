//! The start screen, the Properties quick actions and the tool cursors.

#![allow(clippy::unwrap_used)]

mod common;

use common::{frames, harness, with_block, with_document};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;

#[test]
fn with_no_document_the_start_screen_offers_new_open_presets_and_recent_files() {
    let mut h = harness();
    frames(&mut h);
    h.state_mut()
        .settings
        .recent
        .push(std::path::PathBuf::from("/nowhere/holiday.psd"));
    frames(&mut h);
    assert!(h.query_by_label("Photogon").is_some());
    assert!(
        h.query_by_role_and_label(egui::Role::Button, "New…")
            .is_some()
    );
    assert!(
        h.query_by_role_and_label(egui::Role::Button, "Open…")
            .is_some()
    );
    assert!(
        h.query_by_label("holiday.psd").is_some(),
        "the recent file is listed"
    );
    assert!(h.query_by_label("A4").is_some());
    assert!(h.query_by_label("Full HD 1920 × 1080").is_some());
}

#[test]
fn a_preset_makes_a_document_of_that_size_and_the_screen_goes_away() {
    let mut h = harness();
    frames(&mut h);
    h.get_by_label("Full HD 1920 × 1080").click();
    frames(&mut h);
    let tab = h.state().tab().unwrap();
    assert_eq!((tab.doc.width, tab.doc.height), (1920, 1080));
    assert!(h.query_by_label("Start from a preset").is_none());
}

#[test]
fn the_new_button_opens_the_new_document_dialog() {
    let mut h = harness();
    frames(&mut h);
    h.get_by_role_and_label(egui::Role::Button, "New…").click();
    frames(&mut h);
    assert!(h.state().dialog.is_some());
}

#[test]
fn a_selection_brings_selection_actions_and_deselect_clears_it() {
    let mut h = with_document(60, 40);
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Properties);
    assert!(
        h.query_by_label("Quick Actions: Pixel layer").is_some(),
        "a pixel layer has its own set"
    );
    assert!(
        h.query_by_role_and_label(egui::Role::Button, "Select Subject (basic)")
            .is_some()
    );
    h.state_mut()
        .tab_mut()
        .unwrap()
        .edit("Select", photogon_core::select::select_all);
    frames(&mut h);
    assert!(h.query_by_label("Quick Actions: Selection").is_some());
    h.get_by_role_and_label(egui::Role::Button, "Deselect")
        .click();
    frames(&mut h);
    assert!(photogon_core::select::bounds(&h.state().tab().unwrap().doc).is_none());
    assert!(h.query_by_label("Quick Actions: Pixel layer").is_some());
}

#[test]
fn a_type_layer_offers_type_actions() {
    let mut h = with_block();
    common::text_layer(&mut h, (20.0, 20.0), "Hi");
    frames(&mut h);
    assert!(h.query_by_label("Quick Actions: Type layer").is_some());
    assert!(
        h.query_by_role_and_label(egui::Role::Button, "Warp Text…")
            .is_some()
    );
    assert!(
        h.query_by_role_and_label(egui::Role::Button, "Convert Text to Shape")
            .is_some()
    );
}

#[test]
fn the_document_context_has_image_actions_and_rulers_switches() {
    let mut h = with_document(60, 40);
    // Remove every layer's activity: ask for the context directly.
    use photogon::panels::quick_actions::Context;
    assert_eq!(Context::Document.actions().len(), 4);
    h.state_mut().tab_mut().unwrap().doc.active = None;
    frames(&mut h);
    assert!(h.query_by_label("Quick Actions: Document").is_some());
    h.get_by_role_and_label(egui::Role::CheckBox, "Rulers")
        .click();
    frames(&mut h);
    assert!(h.state().settings.guides.rulers);
}

#[test]
fn the_brush_draws_its_own_ring_and_hides_the_system_cursor_over_the_picture() {
    let mut h = with_document(200, 150);
    common::choose(&mut h, Tool::Brush);
    let at = common::screen(&h, 50.0, 50.0);
    h.hover_at(at);
    frames(&mut h);
    assert_eq!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::None
    );
    // Turned off in Preferences, the system cursor is left alone.
    h.state_mut().settings.tool_cursors = false;
    frames(&mut h);
    assert_ne!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::None
    );
}

#[test]
fn the_type_tool_keeps_the_text_cursor_and_the_hand_keeps_its_own() {
    let mut h = with_document(200, 150);
    common::choose(&mut h, Tool::Text);
    let at = common::screen(&h, 50.0, 50.0);
    h.hover_at(at);
    frames(&mut h);
    assert_eq!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::Text
    );
    common::choose(&mut h, Tool::Hand);
    h.hover_at(at);
    frames(&mut h);
    assert_eq!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::Grab
    );
}
