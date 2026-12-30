//! Tests for options bar presets.

#![allow(clippy::unwrap_used)]

use super::tool_presets::*;
use super::{Options, Tool};
use serde_json::Value;

#[test]
fn every_listed_field_is_a_real_setting() {
    let all = as_object(&Options::default());
    for &tool in Tool::ALL {
        for f in fields(tool) {
            assert!(all.contains_key(*f), "{} lists {f}", tool.label());
        }
    }
}

#[test]
fn a_preset_brings_back_one_tools_settings_and_leaves_the_rest() {
    let mut o = Options::default();
    o.brush.size = 123.0;
    o.pencil.size = 7.0;
    let preset = capture(Tool::Brush, &o, "Big");
    o.brush.size = 5.0;
    o.pencil.size = 9.0;
    assert!(apply(&preset, &mut o));
    assert!((o.brush.size - 123.0).abs() < 1e-3);
    assert!(
        (o.pencil.size - 9.0).abs() < 1e-3,
        "the Pencil was not touched"
    );
}

#[test]
fn factory_settings_undo_a_change() {
    let mut o = Options::default();
    let original = o.feather;
    o.feather = 40.0;
    assert!(apply(&factory(Tool::RectSelect), &mut o));
    assert!((o.feather - original).abs() < 1e-3);
}

#[test]
fn saving_replaces_by_name_and_refuses_blank_names_and_empty_tools() {
    let mut presets = Presets::new();
    let o = Options::default();
    assert!(save(
        &mut presets,
        Tool::Brush,
        capture(Tool::Brush, &o, "A")
    ));
    assert!(save(
        &mut presets,
        Tool::Brush,
        capture(Tool::Brush, &o, "A")
    ));
    assert_eq!(of(&presets, Tool::Brush).len(), 1);
    assert!(!save(
        &mut presets,
        Tool::Brush,
        capture(Tool::Brush, &o, "  ")
    ));
    assert!(!save(
        &mut presets,
        Tool::Hand,
        capture(Tool::Hand, &o, "Hand")
    ));
    delete(&mut presets, Tool::Brush, "A");
    assert!(presets.is_empty());
}

#[test]
fn a_preset_that_no_longer_fits_changes_nothing() {
    let mut o = Options::default();
    let bad = ToolPreset {
        name: "Old".into(),
        values: [("brush".to_owned(), Value::String("nonsense".into()))]
            .into_iter()
            .collect(),
    };
    let before = o.brush.size;
    assert!(!apply(&bad, &mut o));
    assert!((o.brush.size - before).abs() < 1e-6);
}

#[test]
fn only_the_newest_presets_are_kept() {
    let mut presets = Presets::new();
    let o = Options::default();
    for i in 0..MAX_PER_TOOL + 3 {
        save(
            &mut presets,
            Tool::Brush,
            capture(Tool::Brush, &o, &format!("P{i}")),
        );
    }
    let list = of(&presets, Tool::Brush);
    assert_eq!(list.len(), MAX_PER_TOOL);
    assert_eq!(list[0].name, "P3");
}
