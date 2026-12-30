//! Table-driven filters through the UI: menu entries, the generic dialog,
//! the command search, repeat last filter and smart filters.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::tools::Tool;
use photogon_core::LayerKind;
use photogon_core::filter::fx::FxKind;

const BLACK: [u8; 4] = [0, 0, 0, 255];

fn run_fx(h: &mut App, kind: FxKind) {
    let ctx = h.ctx.clone();
    h.state_mut().run_fx(&ctx, kind);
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
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::Deselect);
    h
}

#[test]
fn a_table_filter_opens_a_dialog_previews_and_commits_as_one_step() {
    let mut h = split();
    run_fx(&mut h, FxKind::ShapeBlur);
    assert!(matches!(h.state().dialog, Some(Dialog::Effect(_))));
    assert_ne!(pixel(&h, 46, 50), BLACK, "preview on canvas");
    // The controls come from the table.
    h.get_by_role_and_label(egui::Role::Slider, "Radius (px)");
    h.get_by_role_and_label(egui::Role::ComboBox, "Shape");
    press(&mut h, "OK");
    assert!(h.state().dialog.is_none());
    let blurred = pixel(&h, 46, 50);
    assert_ne!(blurred, BLACK);
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 46, 50), BLACK, "one undo step undoes it");
}

#[test]
fn cancel_leaves_the_picture_alone_and_repeat_last_filter_runs_the_same_filter() {
    let mut h = split();
    run_fx(&mut h, FxKind::SurfaceBlur);
    press(&mut h, "Cancel");
    assert_eq!(pixel(&h, 46, 50), BLACK);
    assert!(!Command::LastFilter.enabled(h.state()));
    run_fx(&mut h, FxKind::ShapeBlur);
    press(&mut h, "OK");
    assert!(Command::LastFilter.enabled(h.state()));
    let once = pixel(&h, 46, 50);
    run_command(&mut h, Command::LastFilter);
    assert_ne!(pixel(&h, 46, 50), once, "repeat applies the filter again");
}

#[test]
fn every_filter_opens_without_trouble_and_leaves_no_dialog_behind() {
    for &kind in FxKind::ALL {
        let mut h = split();
        run_fx(&mut h, kind);
        if h.state().stage.is_some() || matches!(h.state().dialog, Some(Dialog::Displace(_))) {
            // These have a window of their own since 0.3.3.
            press(&mut h, "Cancel");
            assert!(h.state().stage.is_none() && h.state().dialog.is_none());
            continue;
        }
        if kind.spec().params.is_empty() || kind.spec().instant {
            assert!(h.state().dialog.is_none(), "{}", kind.spec().name);
            continue;
        }
        assert!(
            matches!(h.state().dialog, Some(Dialog::Effect(_))),
            "{}",
            kind.spec().name
        );
        press(&mut h, "Cancel");
        assert!(h.state().dialog.is_none() && h.state().preview.is_none());
    }
}

#[test]
fn command_search_finds_filters_by_name() {
    let mut h = split();
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    settle(&mut h);
    h.get_all_by_role(egui::Role::TextInput)
        .last()
        .unwrap()
        .type_text("oil paint");
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(matches!(h.state().dialog, Some(Dialog::Effect(_))));
    press(&mut h, "Cancel");
}

#[test]
fn filters_are_greyed_out_when_the_active_layer_is_hidden() {
    let mut h = with_document(40, 40);
    assert!(photogon::commands::fx::enabled(h.state(), FxKind::LensBlur));
    h.state_mut()
        .tab_mut()
        .unwrap()
        .doc
        .active_layer_mut()
        .unwrap()
        .props
        .visible = false;
    assert!(!photogon::commands::fx::enabled(
        h.state(),
        FxKind::LensBlur
    ));
}

#[test]
fn on_a_smart_object_a_table_filter_becomes_a_smart_filter() {
    let mut h = split();
    run_command(&mut h, Command::ConvertToSmart);
    run_fx(&mut h, FxKind::SmartBlur);
    press(&mut h, "OK");
    let doc = &h.state().tab().unwrap().doc;
    let LayerKind::Smart(spec) = &doc.active_layer().unwrap().props.kind else {
        panic!("not smart");
    };
    assert_eq!(spec.filters.len(), 1);
    assert!(spec.filters[0].filter().and_then(|f| f.fx_kind()) == Some(FxKind::SmartBlur));
}
