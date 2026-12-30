//! Things found by using the program: crop and the zoom, names, File Info,
//! Open As, the numbers of a smart object, and previews that OK uses again.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run, settle, type_into, with_document};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::tools::Tool;
use photogon_core::io;

fn press(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

fn doc(h: &App) -> &photogon_core::Document {
    &h.state().tab().unwrap().doc
}

/// A black box on a layer of its own, 100 by 60 pixels.
fn boxed() -> App {
    let mut h = with_document(300, 200);
    run(&mut h, Command::NewLayer);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (100.0, 70.0), (200.0, 130.0));
    run(&mut h, Command::FillForeground);
    run(&mut h, Command::Deselect);
    h
}

#[test]
fn a_crop_keeps_the_zoom() {
    let mut h = with_document(400, 300);
    h.state_mut().tab_mut().unwrap().view.zoom = 0.5;
    settle(&mut h);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (50.0, 50.0), (150.0, 150.0));
    run(&mut h, Command::CropToSelection);
    settle(&mut h);
    assert_eq!((doc(&h).width, doc(&h).height), (100, 100));
    assert_eq!(h.state().tab().unwrap().view.zoom, 0.5);
}

#[test]
fn file_info_can_be_edited_and_undone() {
    let mut h = with_document(20, 20);
    run(&mut h, Command::FileInfo);
    type_into(&mut h, "Title", "Harbor");
    type_into(&mut h, "Keywords (commas between them)", "boats, sea");
    press(&mut h, "OK");
    let read = |h: &App| io::meta::facts::Facts::read(&doc(h).info.meta);
    assert_eq!(read(&h).title, "Harbor");
    assert_eq!(read(&h).keywords, ["boats", "sea"]);
    run(&mut h, Command::Undo);
    assert_eq!(read(&h).title, "");
}

#[test]
fn open_as_reads_a_file_whose_ending_is_wrong() {
    let mut h = with_document(20, 20);
    let path = common::temp_path("really_a_picture.txt");
    let format = io::ExportFormat::Png;
    let png = common::temp_path("really_a_picture.png");
    io::export(doc(&h), &png, format).unwrap();
    std::fs::rename(&png, &path).unwrap();
    h.state_mut().dialog = Some(Dialog::OpenAs(photogon::dialogs::OpenAs::new(path)));
    settle(&mut h);
    press(&mut h, "Open");
    assert_eq!(h.state().tabs.len(), 2);
    assert_eq!(pixel(&h, 5, 5), [255; 4]);
}

#[test]
fn a_smart_object_remembers_how_much_it_was_scaled() {
    let mut h = boxed();
    run(&mut h, Command::ConvertToSmart);
    run(&mut h, Command::FreeTransform);
    h.state_mut().transform.as_mut().unwrap().params.scale = egui::vec2(0.5, 0.5);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(h.state().transform.is_none());
    run(&mut h, Command::FreeTransform);
    let now = h.state().transform.as_ref().unwrap().params;
    assert!((now.scale.x - 0.5).abs() < 0.01, "{now:?}");
    // Back to all of its size, and nothing is lost.
    h.state_mut().transform.as_mut().unwrap().params.scale = egui::vec2(1.0, 1.0);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(pixel(&h, 104, 74), [0, 0, 0, 255]);
    assert_eq!(pixel(&h, 96, 66), [255; 4]);
}

#[test]
fn a_preview_that_shows_the_whole_picture_is_what_ok_keeps() {
    let mut h = boxed();
    run(&mut h, Command::GaussianBlur);
    settle(&mut h);
    let shown = h.state().preview.as_ref().map(|_| pixel(&h, 99, 100));
    press(&mut h, "OK");
    let kept = pixel(&h, 99, 100);
    assert!(kept[0] > 10 && kept[0] < 245, "blurred: {kept:?}");
    assert!(shown.is_some());
    run(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 99, 100), [255; 4]);
}

#[test]
fn the_layer_under_a_removed_background_is_called_layer_0() {
    let mut h = boxed();
    run(&mut h, Command::Flatten);
    run(&mut h, Command::RemoveBackground);
    let names: Vec<_> = doc(&h).rows();
    let first = doc(&h).layer(names[0].id).unwrap();
    assert_eq!(first.props.name, "Layer 0");
}

#[test]
fn painting_on_a_hidden_layer_says_why_not() {
    let mut h = boxed();
    let id = doc(&h).active.unwrap();
    let tab = h.state_mut().tab_mut().unwrap();
    tab.doc.layer_mut(id).unwrap().props.visible = false;
    choose(&mut h, Tool::Brush);
    drag(&mut h, (20.0, 20.0), (60.0, 20.0));
    settle(&mut h);
    let said = h.state().notice.text().to_owned();
    assert!(said.to_lowercase().contains("hidden"), "{said:?}");
}
