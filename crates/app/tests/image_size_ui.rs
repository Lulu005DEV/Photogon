//! Image Size, Canvas Size and the Image menu.

#![allow(clippy::unwrap_used)]

mod common;

use common::panels::click;
use common::{frames, pixel, run_command, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::dialogs::{Dialog, Extension, SizeDialog};
use photogon_core::transform::Method;

fn dialog(h: &mut common::App) -> &mut SizeDialog {
    match &mut h.state_mut().dialog {
        Some(Dialog::Size(d)) => d,
        _ => panic!("no size dialog"),
    }
}

#[test]
fn percent_the_chain_and_fit_to_set_the_size() {
    let mut h = with_document(900, 600);
    run_command(&mut h, C::ImageSize);
    frames(&mut h);
    h.get_by_label("Preview of the new size");
    let d = dialog(&mut h);
    d.percent = true;
    d.set_length(50.0, true);
    assert_eq!((d.width, d.height), (450, 300));
    d.fit_to(4);
    assert_eq!((d.width, d.height, d.dpi), (1620, 1080, 72.0));
    d.fit_to(7);
    // A4 at 300 pixels to the inch, held by its long side.
    assert_eq!((d.width, d.height, d.dpi), (3508, 2339, 300.0));
    d.original_size();
    assert_eq!((d.width, d.height, d.dpi), (900, 600, 72.0));
}

#[test]
fn the_dialog_shows_sizes_in_memory_and_every_method() {
    let mut h = with_document(1200, 800);
    run_command(&mut h, C::ImageSize);
    dialog(&mut h).set_length(600.0, true);
    frames(&mut h);
    h.get_by_label("703.1K (was 2.7M)");
    h.get_by_label("600 × 400 pixels");
    dialog(&mut h).method = Method::Nearest;
    click(&mut h, "OK");
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height), (600, 400));
}

#[test]
fn a_bigger_canvas_takes_the_chosen_color_on_the_background_only() {
    let mut h = with_document(600, 400);
    h.state_mut().tab_mut().unwrap().edit("Background", |doc| {
        let id = doc.active.unwrap();
        doc.background_from_layer(id);
    });
    run_command(&mut h, C::CanvasSize);
    let d = dialog(&mut h);
    d.relative = true;
    d.set_length(100.0, true);
    assert_eq!((d.width, d.height), (700, 400));
    d.anchor = (0, 1);
    d.extension = Extension::Gray;
    let usual = h.state().tab().unwrap().doc.paper;
    click(&mut h, "OK");
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height), (700, 400));
    assert_eq!(doc.paper, usual);
    assert_eq!(pixel(&h, 650, 200), [128, 128, 128, 255]);
    assert_eq!(pixel(&h, 300, 200), [255; 4]);
}

#[test]
fn a_canvas_without_a_background_layer_grows_transparent() {
    let mut h = with_document(600, 400);
    h.state_mut()
        .tab_mut()
        .unwrap()
        .edit("Layer", |doc| doc.layer_from_background("Layer 0"));
    run_command(&mut h, C::CanvasSize);
    dialog(&mut h).set_length(700.0, true);
    click(&mut h, "OK");
    settle(&mut h);
    assert_eq!(pixel(&h, 690, 200)[3], 0);
}

#[test]
fn duplicate_makes_a_second_document_with_or_without_layers() {
    let mut h = with_document(600, 400);
    run_command(&mut h, C::NewLayer);
    let layers = h.state().tab().unwrap().doc.layers().count();
    assert!(layers > 1);
    run_command(&mut h, C::ImageDuplicate);
    frames(&mut h);
    click(&mut h, "OK");
    settle(&mut h);
    assert_eq!(h.state().tabs.len(), 2);
    let tab = h.state().tab().unwrap();
    assert!(tab.name.ends_with(" copy") && tab.path.is_none() && tab.modified());
    assert_eq!(tab.doc.layers().count(), layers);
    run_command(&mut h, C::ImageDuplicate);
    frames(&mut h);
    click(&mut h, "Duplicate Merged Layers Only");
    click(&mut h, "OK");
    settle(&mut h);
    assert_eq!(h.state().tabs.len(), 3);
    assert_eq!(h.state().tab().unwrap().doc.layers().count(), 1);
}
