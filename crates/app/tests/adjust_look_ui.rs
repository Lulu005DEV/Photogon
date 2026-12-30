//! Curves, Levels and Hue/Saturation as they look since 0.4.0: dots for the
//! channels, and the options of Auto.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, frames, pixel, run_command, settle};
use egui::Modifiers;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon_core::Document;

/// Left half dark and warm, right half light and warm.
fn warm() -> App {
    let mut h = common::harness();
    let mut doc = Document::new(100, 100, Some([200, 180, 150, 255]));
    let id = doc.active.unwrap();
    for y in 0..100 {
        for x in 0..50 {
            let pixels = &mut doc.layer_mut(id).unwrap().pixels;
            pixels.set8(x, y, [80, 70, 50, 255]);
        }
    }
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    h
}

fn press(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
    frames(h);
}

#[test]
fn a_dot_for_every_channel_chooses_the_curve() {
    let mut h = warm();
    run_command(&mut h, Command::Curves);
    for name in ["RGB", "Red", "Green", "Blue"] {
        h.get_by_label(&format!("Channel: {name}"));
    }
    press(&mut h, "Channel: Red");
    let at = h.get_by_label("Curve").rect();
    let up = at.lerp_inside(egui::vec2(0.5, 0.2));
    common::button(&mut h, up, true);
    common::button(&mut h, up, false);
    settle(&mut h);
    let p = pixel(&h, 80, 50);
    assert!(p[0] > 210, "red went up: {p:?}");
    assert_eq!((p[1], p[2]), (180, 150), "the others did not");
}

#[test]
fn auto_stretches_and_alt_click_opens_its_options() {
    let mut h = warm();
    run_command(&mut h, Command::Levels);
    press(&mut h, "Auto");
    let (dark, light) = (pixel(&h, 20, 50), pixel(&h, 80, 50));
    assert!(dark[..3].iter().all(|v| *v < 6), "{dark:?}");
    assert!(light[..3].iter().all(|v| *v > 249), "{light:?}");
    assert!(h.query_by_label("Snap Neutral Midtones").is_none());
    let auto = h.get_by_label("Auto").rect().center();
    common::mouse::click_with(&mut h, auto, Modifiers::ALT);
    settle(&mut h);
    frames(&mut h);
    press(&mut h, "Enhance Monochromatic Contrast");
    let light = pixel(&h, 80, 50);
    assert!(
        light[0] > 249 && light[2] < 225,
        "the cast stays: {light:?}"
    );
    press(&mut h, "Save as defaults");
    use photogon_core::adjust::auto_options::Way;
    assert_eq!(h.state().settings.auto.way, Way::Monochromatic);
}

#[test]
fn the_gallery_has_photoshops_groups_first_and_can_be_in_the_menu() {
    let mut h = warm();
    run_command(&mut h, Command::FilterGallery);
    frames(&mut h);
    for group in ["Artistic", "Brush Strokes", "Sketch", "Texture"] {
        h.get_by_label(group);
    }
    h.get_by_label_contains("Cutout").click();
    settle(&mut h);
    assert_ne!(pixel(&h, 80, 50), [200, 180, 150, 255]);
    h.state_mut().dialog = None;
    h.state_mut().settings.view.gallery_names = true;
    frames(&mut h);
    h.get_by_label("Filter").click();
    frames(&mut h);
    assert!(h.query_by_label_contains("Brush Strokes").is_some());
}
