//! Smart objects and smart filters through the UI.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::LayerKind;

const BLACK: [u8; 4] = [0, 0, 0, 255];

fn press(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

/// A white page; the left half is black, on a layer made smart.
fn smart() -> App {
    let mut h = with_document(100, 100);
    run_command(&mut h, Command::NewLayer);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (0.0, 0.0), (50.0, 100.0));
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::Deselect);
    assert!(Command::ConvertToSmart.enabled(h.state()));
    run_command(&mut h, Command::ConvertToSmart);
    h
}

fn filters(h: &App) -> Vec<(bool, f32)> {
    let doc = &h.state().tab().unwrap().doc;
    match &doc.active_layer().unwrap().props.kind {
        LayerKind::Smart(spec) => spec
            .filters
            .iter()
            .map(|f| (f.enabled, f.opacity))
            .collect(),
        other => panic!("not a smart object: {other:?}"),
    }
}

#[test]
fn converting_keeps_the_picture_and_cannot_be_done_twice() {
    let mut h = smart();
    assert_eq!(pixel(&h, 10, 50), BLACK);
    assert_eq!(pixel(&h, 90, 50), [255; 4]);
    assert!(!Command::ConvertToSmart.enabled(h.state()));
    assert!(Command::Rasterize.enabled(h.state()));
    run_command(&mut h, Command::Undo);
    let kind = &h
        .state()
        .tab()
        .unwrap()
        .doc
        .active_layer()
        .unwrap()
        .props
        .kind;
    assert!(matches!(kind, LayerKind::Raster));
}

#[test]
fn a_filter_becomes_a_smart_filter_that_can_be_switched_off_and_removed() {
    let mut h = smart();
    assert!(Command::GaussianBlur.enabled(h.state()));
    // Equalize works out its settings from the pixels, so it asks for some.
    run_command(&mut h, Command::Equalize);
    assert!(h.query_by_label("Rasterize").is_some());
    press(&mut h, "Cancel");
    run_command(&mut h, Command::GaussianBlur);
    press(&mut h, "OK");
    assert_eq!(filters(&h), vec![(true, 1.0)]);
    let blurred = pixel(&h, 49, 50);
    assert_ne!(blurred, BLACK);

    // The Layers panel lists it under the layer.
    let name = "Gaussian Blur of Layer 1";
    press(&mut h, &format!("Hide {name}"));
    assert_eq!(filters(&h), vec![(false, 1.0)]);
    assert_eq!(pixel(&h, 49, 50), BLACK, "off shows the original");

    h.get_by_label(name).click_secondary();
    settle(&mut h);
    press(&mut h, "Delete Smart Filter");
    assert!(filters(&h).is_empty());
}

#[test]
fn one_undo_step_per_filter_and_the_original_is_never_touched() {
    let mut h = smart();
    let steps = h.state().tab().unwrap().history.applied();
    run_command(&mut h, Command::GaussianBlur);
    press(&mut h, "OK");
    assert_eq!(h.state().tab().unwrap().history.applied(), steps + 1);
    run_command(&mut h, Command::Undo);
    assert!(filters(&h).is_empty());
    assert_eq!(pixel(&h, 49, 50), BLACK);
    run_command(&mut h, Command::Redo);
    assert_eq!(filters(&h).len(), 1);
}

#[test]
fn rasterize_keeps_the_filtered_picture() {
    let mut h = smart();
    run_command(&mut h, Command::GaussianBlur);
    press(&mut h, "OK");
    let blurred = pixel(&h, 49, 50);
    run_command(&mut h, Command::Rasterize);
    let kind = &h
        .state()
        .tab()
        .unwrap()
        .doc
        .active_layer()
        .unwrap()
        .props
        .kind;
    assert!(matches!(kind, LayerKind::Raster));
    assert_eq!(pixel(&h, 49, 50), blurred);
    assert!(
        Command::Levels.enabled(h.state()),
        "a plain layer takes adjustments again"
    );
}
