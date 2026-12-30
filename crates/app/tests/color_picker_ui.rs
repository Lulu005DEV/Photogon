//! The Color Picker dialog.

#![allow(clippy::unwrap_used)]

mod common;

use common::mouse::{click_at, move_to};
use common::{App, click, frames, screen, settle, steps, type_into, with_document};
use egui::{Key, PointerButton, pos2};
use egui_kittest::kittest::Queryable;

const TITLE: &str = "Color Picker (Foreground Color)";

fn open(h: &mut App) {
    click(h, "Foreground color");
    frames(h);
    h.get_by_label(TITLE);
}

fn choose_lab(h: &mut App) {
    h.get_by(|n| n.value().as_deref() == Some("CMYK")).click();
    frames(h);
    h.get_by_label("Lab").click();
    frames(h);
}

fn is_open(h: &App) -> bool {
    photogon::color_picker::is_open(&h.ctx)
}

#[test]
fn a_typed_code_changes_the_color_ok_keeps_it_and_cancel_brings_the_old_one_back() {
    let mut h = with_document(640, 420);
    open(&mut h);
    type_into(&mut h, "Hex code", "3366CC");
    assert_eq!(
        h.state().foreground,
        [0x33, 0x66, 0xCC, 255],
        "shown at once"
    );
    click(&mut h, "OK");
    frames(&mut h);
    assert!(!is_open(&h));
    assert_eq!(h.state().foreground, [0x33, 0x66, 0xCC, 255]);
    open(&mut h);
    type_into(&mut h, "Hex code", "FF0000");
    click(&mut h, "Cancel");
    frames(&mut h);
    assert!(!is_open(&h));
    assert_eq!(h.state().foreground, [0x33, 0x66, 0xCC, 255]);
}

#[test]
fn enter_accepts_and_escape_cancels() {
    let mut h = with_document(640, 420);
    h.state_mut().foreground = [10, 200, 30, 255];
    open(&mut h);
    type_into(&mut h, "Hex code", "112233");
    h.key_press(Key::Enter);
    frames(&mut h);
    assert!(!is_open(&h) && h.state().foreground == [0x11, 0x22, 0x33, 255]);
    open(&mut h);
    type_into(&mut h, "Red", "255");
    h.key_press(Key::Tab);
    frames(&mut h);
    assert_eq!(h.state().foreground[0], 255);
    click_at(&mut h, pos2(900.0, 640.0), PointerButton::Secondary);
    h.key_press(Key::Escape);
    frames(&mut h);
    h.key_press(Key::Escape);
    frames(&mut h);
    assert!(!is_open(&h));
    assert_eq!(h.state().foreground, [0x11, 0x22, 0x33, 255]);
}

#[test]
fn the_field_and_the_slider_follow_the_chosen_component() {
    let mut h = with_document(640, 420);
    h.state_mut().foreground = [255, 0, 0, 255];
    open(&mut h);
    let field = h.get_by_label("Color field").rect();
    let slider = h.get_by_label("Color slider").rect();
    // Hue on the slider: the top right of the field is the full color.
    click_at(
        &mut h,
        slider.lerp_inside(egui::vec2(0.5, 1.0 / 3.0)),
        PointerButton::Primary,
    );
    let [r, g, b, _] = h.state().foreground;
    assert!(
        b == 255 && g < 12 && r < 12,
        "two thirds up is blue: {r} {g} {b}"
    );
    click_at(
        &mut h,
        field.lerp_inside(egui::vec2(0.0, 0.5)),
        PointerButton::Primary,
    );
    let c = h.state().foreground;
    assert!(
        c[0] == c[1] && c[1] == c[2] && c[0].abs_diff(128) < 4,
        "gray: {c:?}"
    );
    // Lightness on the slider: the field is a and b now. Lab is one choice of
    // the list that shows CMYK at first.
    choose_lab(&mut h);
    click(&mut h, "Lightness on the slider");
    click_at(
        &mut h,
        field.lerp_inside(egui::vec2(0.9, 0.5)),
        PointerButton::Primary,
    );
    let c = h.state().foreground;
    assert!(c[0] > c[1].saturating_add(60), "towards red: {c:?}");
    click(&mut h, "Green on the slider");
    click_at(
        &mut h,
        slider.lerp_inside(egui::vec2(0.5, 0.0)),
        PointerButton::Primary,
    );
    assert_eq!(h.state().foreground[1], 255);
}

#[test]
fn a_click_on_the_picture_takes_its_color() {
    let mut h = with_document(640, 420);
    let tab = h.state_mut().tab_mut().unwrap();
    let layer = tab.doc.active_layer_mut().unwrap();
    for y in 0..420 {
        for x in 0..640 {
            let c = if x < 100 {
                [20, 140, 90, 255]
            } else {
                [255; 4]
            };
            layer.pixels.set8(x, y, c);
        }
    }
    settle(&mut h);
    let before = steps(&h);
    open(&mut h);
    let at = screen(&h, 20.0, 40.0);
    move_to(&mut h, at);
    click_at(&mut h, at, PointerButton::Primary);
    assert!(is_open(&h), "the click does not close it");
    assert_eq!(h.state().foreground, [20, 140, 90, 255]);
    click(&mut h, "OK");
    frames(&mut h);
    assert_eq!(steps(&h), before, "nothing was painted");
}

#[test]
fn web_colors_warnings_the_current_swatch_and_add_to_swatches() {
    let mut h = with_document(640, 420);
    h.state_mut().foreground = [0, 0, 250, 255];
    open(&mut h);
    click(&mut h, "Out of gamut warning");
    let printable = h.state().foreground;
    assert_ne!(printable, [0, 0, 250, 255]);
    assert!(h.query_by_label("Out of gamut warning").is_none());
    click(&mut h, "Not web safe warning");
    let c = h.state().foreground;
    assert!(c[..3].iter().all(|v| v % 51 == 0), "{c:?}");
    assert!(h.query_by_label("Not web safe warning").is_none());
    click(&mut h, "Current color");
    assert_eq!(h.state().foreground, [0, 0, 250, 255]);
    click(&mut h, "Only Web Colors");
    assert_eq!(h.state().foreground, [0, 0, 255, 255]);
    let count = h.state().swatches.list.len();
    click(&mut h, "Add to Swatches");
    assert_eq!(h.state().swatches.list.len(), count + 1);
    assert_eq!(h.state().swatches.list[count].color, [0, 0, 255, 255]);
    h.get_by_label("Added to Swatches.");
}

#[test]
fn inks_can_be_typed_and_stay_as_typed() {
    let mut h = with_document(640, 420);
    open(&mut h);
    for (ink, v) in [
        ("Cyan", "0"),
        ("Magenta", "100"),
        ("Yellow", "100"),
        ("Black ink", "0"),
    ] {
        type_into(&mut h, ink, v);
        h.key_press(Key::Tab);
        frames(&mut h);
    }
    let c = h.state().foreground;
    assert!(c[0] > 180 && c[1] < 60 && c[2] < 70, "press red: {c:?}");
    let shown = h.get_by_label("Magenta").value().unwrap_or_default();
    assert!(shown.starts_with("100"), "{shown}");
}

#[test]
fn colors_that_were_kept_are_shared_with_swatches() {
    let mut h = with_document(640, 420);
    open(&mut h);
    type_into(&mut h, "Hex code", "3366CC");
    click(&mut h, "Cancel");
    frames(&mut h);
    assert!(h.state().settings.recent_colors.is_empty(), "not kept");
    open(&mut h);
    type_into(&mut h, "Hex code", "3366CC");
    click(&mut h, "OK");
    frames(&mut h);
    let blue = [0x33, 0x66, 0xCC, 255];
    assert_eq!(h.state().settings.recent_colors, vec![blue]);
    h.state_mut().foreground = [200, 10, 10, 255];
    frames(&mut h);
    assert_eq!(h.state().settings.recent_colors.len(), 2);
    h.state_mut()
        .open_panel(photogon::workspace::layout::PanelId::Swatches);
    frames(&mut h);
    h.get_by_label("Recent color #3366CC").click();
    frames(&mut h);
    assert_eq!(h.state().foreground, blue);
}
