//! Sky Replacement (basic) through the dialog and the menus.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, pixel, run_command, settle, temp_path, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon_core::Document;
use photogon_core::filter::fx::{FxKind, Group};

fn press(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

/// Smooth blue sky above a noisy green field.
fn landscape() -> App {
    scene(30)
}

/// The same scene with the sky ending at row `horizon`.
fn scene(horizon: i32) -> App {
    let mut h = with_document(80, 60);
    let mut doc = Document::new(80, 60, Some([255; 4]));
    let layer = doc.active_layer_mut().unwrap();
    for y in 0..60 {
        for x in 0..80 {
            layer.pixels.set8(
                x,
                y,
                if y < horizon {
                    [90, 140, 220, 255]
                } else {
                    let n = ((x * 37 + y * 91) % 23) as u8 * 3;
                    [20 + n, 70 + n, 25, 255]
                },
            );
        }
    }
    h.state_mut().tab_mut().unwrap().doc = doc;
    h
}

fn layer_count(h: &App) -> usize {
    h.state().tab().unwrap().doc.layers().count()
}

#[test]
fn the_dialog_replaces_the_sky_in_one_undo_step() {
    let mut h = landscape();
    assert!(Command::SkyReplacement.enabled(h.state()));
    let before = (layer_count(&h), pixel(&h, 40, 5), pixel(&h, 40, 50));
    run_command(&mut h, Command::SkyReplacement);
    press(&mut h, "Sunset");
    press(&mut h, "OK");
    assert_eq!(layer_count(&h), before.0 + 1);
    assert_ne!(pixel(&h, 40, 5), before.1, "the sky changed");
    assert_eq!(pixel(&h, 40, 50), before.2, "the ground did not");
    run_command(&mut h, Command::Undo);
    assert_eq!(layer_count(&h), before.0);
    assert_eq!(pixel(&h, 40, 5), before.1);
}

#[test]
fn a_picture_without_sky_says_so_and_changes_nothing() {
    let mut h = scene(0);
    let layers = layer_count(&h);
    run_command(&mut h, Command::SkyReplacement);
    press(&mut h, "OK");
    assert_eq!(layer_count(&h), layers);
    assert!(h.state().status.contains("no sky was found"));
}

#[test]
fn a_sky_can_come_from_an_image_file() {
    let path = temp_path("sky.png");
    image::RgbImage::from_pixel(40, 30, image::Rgb([240, 120, 20]))
        .save(&path)
        .unwrap();
    let mut h = landscape();
    h.state_mut().picker = Box::new(FixedPicker(path));
    run_command(&mut h, Command::SkyReplacement);
    press(&mut h, "Image file…");
    press(&mut h, "OK");
    let [r, g, b, _] = pixel(&h, 40, 5);
    assert!(r > 200 && g < 150 && b < 60, "{r} {g} {b}");
}

#[test]
fn the_edit_menu_lists_it_and_the_blur_menu_lists_the_gallery_blurs() {
    let mut h = landscape();
    h.get_by_label("Edit").click();
    h.run();
    assert!(h.query_by_label("Sky Replacement (basic)…").is_some());
    h.key_press(egui::Key::Escape);
    h.run();
    let blurs: Vec<&str> = FxKind::in_group(Group::Blur)
        .map(|k| k.spec().name)
        .collect();
    for name in [
        "Field Blur",
        "Iris Blur",
        "Tilt-Shift Blur",
        "Spin Blur",
        "Path Blur",
    ] {
        assert!(blurs.contains(&name), "{name} is not under Blur");
    }
}
