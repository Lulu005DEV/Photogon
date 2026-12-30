//! Filter Gallery, Match Color and the camera filters through the UI.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::{Dialog, Effect};
use photogon::tools::Tool;
use photogon_core::Document;
use photogon_core::filter::fx::FxKind;

const BLACK: [u8; 4] = [0, 0, 0, 255];

fn press(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

/// Only the first group is open at the start.
fn add_effect(h: &mut App, group: &str, name: &str) {
    if stack_len(h) > 0 {
        press(h, "New effect layer: the next effect you pick is added");
    }
    if h.query_all_by_label(name).next().is_none() {
        press(h, group);
        common::frames(h);
    }
    h.get_all_by_role_and_label(egui::Role::Button, name)
        .next()
        .unwrap()
        .click();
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

fn stack_len(h: &App) -> usize {
    match &h.state().dialog {
        Some(Dialog::Effect(d)) => match &d.effect {
            Effect::Stack(g) => g.items.len(),
            _ => 0,
        },
        _ => 0,
    }
}

#[test]
fn the_gallery_stacks_effects_previews_them_and_commits_one_undo_step() {
    let mut h = split();
    run_command(&mut h, Command::FilterGallery);
    assert_eq!(stack_len(&h), 0);
    assert_eq!(pixel(&h, 46, 50), BLACK, "an empty stack changes nothing");
    add_effect(&mut h, "Blur", "Gaussian Blur");
    assert_eq!(stack_len(&h), 1);
    assert_ne!(pixel(&h, 46, 50), BLACK, "the blur previews");
    add_effect(&mut h, "Blur", "Box Blur");
    assert_eq!(stack_len(&h), 2);
    press(&mut h, "OK");
    assert!(h.state().dialog.is_none());
    let done = pixel(&h, 46, 50);
    assert_ne!(done, BLACK);
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 46, 50), BLACK, "both effects undo together");
    run_command(&mut h, Command::Redo);
    assert_eq!(pixel(&h, 46, 50), done);
}

#[test]
fn an_effect_can_be_removed_from_the_stack_and_cancel_changes_nothing() {
    let mut h = split();
    run_command(&mut h, Command::FilterGallery);
    add_effect(&mut h, "Blur", "Gaussian Blur");
    assert_ne!(pixel(&h, 46, 50), BLACK);
    press(&mut h, "Delete effect layer");
    assert_eq!(stack_len(&h), 0);
    assert_eq!(pixel(&h, 46, 50), BLACK, "the preview follows the stack");
    add_effect(&mut h, "Blur", "Gaussian Blur");
    press(&mut h, "Cancel");
    assert_eq!(pixel(&h, 46, 50), BLACK);
}

fn two_pictures() -> App {
    let mut h = common::harness();
    assert!(!Command::MatchColor.enabled(h.state()), "needs a picture");
    h.state_mut()
        .new_untitled(Document::new(40, 40, Some([60, 90, 200, 255])));
    settle(&mut h);
    assert!(
        Command::MatchColor.enabled(h.state()),
        "a picture alone can still have its colors and brightness set"
    );
    h.state_mut()
        .new_untitled(Document::new(40, 40, Some([120, 120, 120, 255])));
    settle(&mut h);
    h
}

#[test]
fn match_color_takes_the_colours_of_another_open_picture() {
    let mut h = two_pictures();
    assert!(Command::MatchColor.enabled(h.state()));
    run_command(&mut h, Command::MatchColor);
    h.get_by_role_and_label(egui::Role::ComboBox, "Source");
    for name in ["Luminance", "Color Intensity", "Fade"] {
        h.get_by_role_and_label(egui::Role::Slider, name);
    }
    let p = pixel(&h, 10, 10);
    assert!(p[2] > p[0] + 20, "bluer in the preview: {p:?}");
    press(&mut h, "OK");
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 10, 10), [120, 120, 120, 255]);
}

#[test]
fn the_camera_filter_opens_from_the_table_and_exposure_brightens() {
    let mut h = with_document(60, 60);
    h.state_mut().foreground = [100, 100, 100, 255];
    run_command(&mut h, Command::FillForeground);
    let ctx = h.ctx.clone();
    h.state_mut().run_fx(&ctx, FxKind::CameraRaw);
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::Slider, "Temperature");
    h.get_by_role_and_label(egui::Role::Slider, "Exposure (stops)")
        .set_value_accesskit(1.0);
    settle(&mut h);
    assert!(pixel(&h, 30, 30)[0] > 170);
    press(&mut h, "OK");
}

#[test]
fn on_a_smart_object_each_stacked_effect_becomes_its_own_smart_filter() {
    let mut h = split();
    run_command(&mut h, Command::ConvertToSmart);
    assert!(Command::FilterGallery.enabled(h.state()));
    run_command(&mut h, Command::FilterGallery);
    add_effect(&mut h, "Blur", "Gaussian Blur");
    add_effect(&mut h, "Blur", "Box Blur");
    press(&mut h, "OK");
    let doc = &h.state().tab().unwrap().doc;
    let photogon_core::LayerKind::Smart(spec) = &doc.active_layer().unwrap().props.kind else {
        panic!("not smart");
    };
    assert_eq!(spec.filters.len(), 2, "two editable smart filters");
}

#[test]
fn upscale_multiplies_the_size_and_undoes_in_one_step() {
    let mut h = with_document(30, 20);
    assert!(Command::Upscale.enabled(h.state()));
    run_command(&mut h, Command::Upscale);
    press(&mut h, "3×");
    press(&mut h, "OK");
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height), (90, 60));
    run_command(&mut h, Command::Undo);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height), (30, 20));
}

fn striped() -> App {
    let mut h = with_document(100, 100);
    h.state_mut().foreground = [0, 0, 0, 255];
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (0.0, 0.0), (100.0, 100.0));
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::Deselect);
    drag(&mut h, (45.0, 0.0), (50.0, 100.0));
    h.state_mut().foreground = [255, 255, 255, 255];
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::Deselect);
    h
}

#[test]
fn liquify_drags_the_picture_with_the_brush_and_undoes_in_one_step() {
    let mut h = striped();
    assert_eq!(pixel(&h, 47, 50), [255; 4]);
    assert_eq!(pixel(&h, 10, 50), [0, 0, 0, 255]);
    assert!(Command::Liquify.enabled(h.state()));
    run_command(&mut h, Command::Liquify);
    for tool in [
        "Forward Warp Tool (W)",
        "Reconstruct Tool (R)",
        "Smooth Tool (E)",
        "Twirl Clockwise Tool (C)",
        "Pucker Tool (S)",
        "Bloat Tool (B)",
        "Push Left Tool (O)",
        "Freeze Mask Tool (F)",
        "Thaw Mask Tool (D)",
    ] {
        h.get_by_label(tool);
    }
    let area = h.get_by_label("Liquify picture").rect();
    let at = |fx: f32| area.center() + egui::vec2((fx - 0.5) * 100.0, 0.0);
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(at(0.47)));
    h.step();
    common::button(&mut h, at(0.47), true);
    h.step();
    for i in 1..=8 {
        let x = 0.47 + 0.2 * (i as f32 / 8.0);
        h.input_mut().events.push(egui::Event::PointerMoved(at(x)));
        h.step();
    }
    common::button(&mut h, at(0.67), false);
    settle(&mut h);
    press(&mut h, "OK");
    assert!(h.state().dialog.is_none());
    assert_ne!(
        pixel(&h, 47, 50),
        [255; 4],
        "the stripe moved away from x 47"
    );
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 47, 50), [255; 4]);
}
