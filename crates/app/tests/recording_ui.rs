//! 0.3 Phase 16: recording covers selections, layers, text and painting, and
//! the Actions panel can be searched.

#![allow(clippy::unwrap_used)]

mod common;

use common::{
    App, choose, drag, frames, only_panel, pixel, run_command, settle, text_layer, type_into,
    with_document,
};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::tools::Tool;
use photogon::workspace::layout::PanelId;
use photogon_core::LayerKind;
use photogon_core::doc::Row;

const RED: [u8; 4] = [255, 0, 0, 255];

fn steps(h: &App) -> Vec<String> {
    let actions = &h.state().settings.actions;
    let all = actions.last().map(|a| a.steps.iter());
    all.into_iter().flatten().map(|s| s.label()).collect()
}

fn names(h: &App) -> Vec<String> {
    let doc = &h.state().tab().unwrap().doc;
    let name = |r: &Row| doc.layer(r.id).unwrap().props.name.clone();
    doc.rows().iter().map(name).collect()
}

fn record(h: &mut App) {
    h.state_mut().start_recording();
    frames(h);
}

fn play(h: &mut App) {
    let ctx = h.ctx.clone();
    h.state_mut().play_action(&ctx, 0);
    settle(h);
}

#[test]
fn a_selection_a_fill_and_a_layer_are_played_again() {
    let mut h = with_document(200, 200);
    record(&mut h);
    run_command(&mut h, C::NewLayer);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (20.0, 20.0), (80.0, 80.0));
    h.state_mut().foreground = RED;
    run_command(&mut h, C::FillForeground);
    run_command(&mut h, C::Deselect);
    h.state_mut().stop_recording();
    let status = h.state().status.clone();
    assert_eq!(
        steps(&h),
        ["New layer", "Set selection", "Fill", "Deselect"],
        "{status}"
    );
    assert!(!status.contains("could not"), "{status}");

    let mut other = with_document(200, 200);
    other.state_mut().settings.actions = h.state().settings.actions.clone();
    play(&mut other);
    assert_eq!(names(&other).len(), 2);
    assert_eq!(pixel(&other, 50, 50), RED);
    assert_eq!(pixel(&other, 90, 50), [255; 4]);
    assert!(other.state().tab().unwrap().doc.selection.is_none());
}

#[test]
fn text_layer_settings_and_strokes_are_played_again() {
    let mut h = with_document(300, 200);
    record(&mut h);
    text_layer(&mut h, (40.0, 60.0), "Hello");
    let id = h.state().tab().unwrap().doc.active.unwrap();
    h.state_mut()
        .tab_mut()
        .unwrap()
        .edit("Master Opacity Change", |d| {
            d.layer_mut(id).unwrap().props.opacity = 0.5;
        });
    settle(&mut h);
    run_command(&mut h, C::NewLayer);
    choose(&mut h, Tool::Brush);
    h.state_mut().foreground = RED;
    h.state_mut().tools.options.brush.size = 20.0;
    drag(&mut h, (100.0, 150.0), (200.0, 150.0));
    h.state_mut().stop_recording();
    let made = steps(&h);
    assert_eq!(made.len(), 4, "{made:?} {}", h.state().status);
    assert!(made[0].starts_with("New text"), "{made:?}");
    assert_eq!(made[1], "Set layer opacity");
    assert_eq!(made[3], "Brush stroke");

    let mut other = with_document(300, 200);
    other.state_mut().settings.actions = h.state().settings.actions.clone();
    play(&mut other);
    let (a, b) = (names(&h), names(&other));
    assert_eq!(a, b);
    assert_eq!(pixel(&other, 150, 150), RED);
    let doc = &other.state().tab().unwrap().doc;
    let text = doc
        .layers()
        .find(|l| matches!(l.props.kind, LayerKind::Text(_)));
    assert!((text.unwrap().props.opacity - 0.5).abs() < 1e-3);
}

#[test]
fn undo_takes_steps_back_and_what_cannot_be_recorded_is_named() {
    let mut h = with_document(200, 200);
    record(&mut h);
    run_command(&mut h, C::NewLayer);
    run_command(&mut h, C::Undo);
    run_command(&mut h, C::SelectAll);
    run_command(&mut h, C::Invert);
    // Pasted pixels come from outside.
    run_command(&mut h, C::Copy);
    run_command(&mut h, C::Paste);
    h.state_mut().stop_recording();
    assert_eq!(steps(&h), ["Select All", "Adjustment: Invert"]);
    let status = h.state().status.clone();
    assert!(status.contains("could not be recorded: Paste"), "{status}");
}

#[test]
fn the_panel_finds_actions_by_name_description_and_step() {
    let mut h = with_document(200, 200);
    record(&mut h);
    run_command(&mut h, C::SelectAll);
    h.state_mut().stop_recording();
    let first = h.state().settings.actions[0].clone();
    let list = &mut h.state_mut().settings.actions;
    list.push(photogon_core::automate::Action {
        name: "Second".into(),
        description: "Makes it warm".into(),
        steps: Vec::new(),
    });
    only_panel(&mut h, PanelId::Actions);
    assert!(h.query_by_label(&first.name).is_some());
    type_into(&mut h, "Search actions", "warm");
    settle(&mut h);
    assert!(h.query_by_label(&first.name).is_none());
    assert!(h.query_by_label("Second").is_some());
    h.state_mut().workspace.automation.search = "select all".into();
    settle(&mut h);
    assert!(h.query_by_label(&first.name).is_some());
    assert!(h.query_by_label("Second").is_none());
}

#[test]
fn camera_raw_is_recorded_and_done_again() {
    let mut h = with_document(60, 60);
    h.state_mut().foreground = [110, 110, 110, 255];
    run_command(&mut h, C::FillForeground);
    record(&mut h);
    run_command(&mut h, C::CameraRawFilter);
    settle(&mut h);
    let s = h.state_mut().develop.as_mut().unwrap();
    s.now().knobs.0[photogon_core::develop::knobs::EXPOSURE] = 1.0;
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    h.state_mut().stop_recording();
    assert_eq!(steps(&h), ["Filter: Camera Raw"]);
    let once = pixel(&h, 30, 30);
    play(&mut h);
    assert!(pixel(&h, 30, 30)[0] > once[0] + 20);
}
