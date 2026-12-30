//! Swatches, the HSB and Lab pickers, the colour readout and the Eyedropper
//! picking from the desktop.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::{App, settle, temp_path};
use egui::{Event, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::panels::color_spaces::Picker;
use photogon::settings::Config;
use photogon::swatches::SwatchLibrary;

/// A tall window with its settings folder in `dir`.
fn app_in(dir: &Path) -> App {
    let config = Config::in_dir(dir);
    let mut h: App = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1360.0, 2200.0))
        .with_step_dt(1.0 / 60.0)
        .build_eframe(move |cc| photogon::PhotogonApp::with_config(&cc.egui_ctx, Some(config)));
    let doc = photogon_core::Document::new(120, 80, Some([255; 4]));
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    h
}

fn fresh(tag: &str) -> std::path::PathBuf {
    let dir = temp_path(tag);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn open_swatches(h: &mut App) {
    common::only_panel(h, photogon::workspace::layout::PanelId::Swatches);
}

#[test]
fn clicking_a_swatch_sets_the_foreground_and_alt_click_the_background() {
    let mut h = app_in(&fresh("swatch-click"));
    open_swatches(&mut h);
    h.get_by_label("Swatch Red").click();
    h.step();
    assert_eq!(h.state().foreground, [215, 38, 38, 255]);
    // egui hit-tests against the previous frame, so the pointer arrives first.
    h.get_by_label("Swatch Navy").hover();
    h.step();
    h.get_by_label("Swatch Navy")
        .click_modifiers(Modifiers::ALT);
    h.step();
    assert_eq!(h.state().background, [20, 36, 100, 255]);
    assert_eq!(h.state().foreground, [215, 38, 38, 255], "unchanged");
}

#[test]
fn swatches_are_added_deleted_and_kept_across_a_restart() {
    let dir = fresh("swatch-keep");
    let mut h = app_in(&dir);
    open_swatches(&mut h);
    let before = h.state().swatches.list.len();
    h.state_mut().foreground = [1, 2, 3, 255];
    h.get_by_label("Add foreground").click();
    h.step();
    assert_eq!(h.state().swatches.list.len(), before + 1);
    assert_eq!(
        h.state().swatches.list.last().unwrap().color,
        [1, 2, 3, 255]
    );
    assert!(h.state_mut().swatches.remove(0).is_none());
    drop(h);
    let (again, notes) = SwatchLibrary::load(Some(dir));
    assert!(notes.is_empty());
    assert_eq!(again.list.len(), before);
    assert_eq!(again.list.last().unwrap().color, [1, 2, 3, 255]);
    assert_ne!(again.list[0].name, "Black", "the first one was deleted");
}

#[test]
fn reset_swatches_asks_twice() {
    let mut h = app_in(&fresh("swatch-reset"));
    open_swatches(&mut h);
    h.state_mut().swatches.remove(0);
    let trimmed = h.state().swatches.list.len();
    h.get_by_label("Reset swatches").click();
    h.step();
    h.step();
    assert_eq!(
        h.state().swatches.list.len(),
        trimmed,
        "one click only asks"
    );
    h.get_by_label("Click again to reset").click();
    h.step();
    assert!(h.state().swatches.list.len() > trimmed);
}

#[test]
fn the_hsb_and_lab_pickers_show_their_sliders() {
    let mut h = app_in(&fresh("pickers"));
    h.state_mut().tools.options.picker = Picker::Hsb;
    for _ in 0..3 {
        h.step();
    }
    for label in ["Hue", "Saturation", "Brightness"] {
        assert!(h.query_all_by_label(label).count() > 0, "{label}");
    }
    h.state_mut().tools.options.picker = Picker::Lab;
    for _ in 0..3 {
        h.step();
    }
    assert!(h.query_all_by_label("L").count() > 0);
    assert!(h.query_all_by_label("Hue").count() == 0, "HSB is gone");
}

#[test]
fn the_readout_shows_the_foreground_and_the_colour_under_the_pointer() {
    let mut h = app_in(&fresh("readout"));
    h.state_mut().foreground = [200, 40, 40, 255];
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    tab.doc
        .layer_mut(id)
        .unwrap()
        .pixels
        .set8(10, 10, [10, 120, 230, 255]);
    settle(&mut h);
    assert!(h.query_by_label_contains("RGB 200 40 40").is_some());
    let over = common::screen(&h, 10.5, 10.5);
    h.input_mut().events.push(Event::PointerMoved(over));
    h.step();
    h.step();
    assert!(h.query_by_label_contains("RGB 10 120 230").is_some());
    assert!(h.query_by_label_contains("HSB 210").is_some());
}

#[test]
fn picking_from_the_desktop_sets_a_colour_and_says_when_it_cannot() {
    let mut h = app_in(&fresh("desktop"));
    h.state_mut().screen_sampler = |x, y| Some([x as u8, y as u8, 7, 255]);
    photogon::tools::pick_from_desktop(h.state_mut(), Some((11, 22)), false);
    assert_eq!(h.state().foreground, [11, 22, 7, 255]);
    assert_eq!(h.state().screen_colour, Some([11, 22, 7, 255]));
    photogon::tools::pick_from_desktop(h.state_mut(), Some((33, 44)), true);
    assert_eq!(h.state().background, [33, 44, 7, 255]);
    h.state_mut().screen_sampler = |_, _| None;
    photogon::tools::pick_from_desktop(h.state_mut(), Some((1, 1)), false);
    assert!(h.state().status.contains("needs Windows"));
    assert_eq!(h.state().screen_colour, None);
    assert_eq!(h.state().foreground, [11, 22, 7, 255], "kept");
}

#[test]
fn hovering_the_picture_does_not_resize_the_panels() {
    // A wide readout once widened the side panel the moment the pointer
    // reached the canvas, which moved the picture under the pointer.
    let mut h = common::with_document(100, 100);
    let area = |h: &App| h.state().tab().unwrap().view.area;
    let before = area(&h);
    let over = common::screen(&h, 50.0, 50.0);
    h.input_mut().events.push(Event::PointerMoved(over));
    h.step();
    h.step();
    assert_eq!(area(&h), before);
}
