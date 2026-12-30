//! Artboards through the UI: adding, wrapping the page, editing, exporting.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, pixel, run_command, settle, temp_path, with_document};
use egui::Role;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon_core::{IRect, LayerKind};

const WHITE: [u8; 4] = [255; 4];

fn width(h: &App) -> u32 {
    h.state().tab().unwrap().doc.width
}

#[test]
fn a_new_artboard_widens_the_canvas_and_undo_takes_it_back() {
    let mut h = with_document(100, 80);
    assert!(Command::NewArtboard.enabled(h.state()));
    run_command(&mut h, Command::NewArtboard);
    assert_eq!(width(&h), 100 + 64 + 100);
    let doc = &h.state().tab().unwrap().doc;
    let board = doc.active_layer().unwrap();
    assert!(board.props.artboard.is_some());
    assert!(matches!(board.props.kind, LayerKind::Group { .. }));
    assert_eq!(pixel(&h, 200, 40), WHITE, "the artboard's white page");

    run_command(&mut h, Command::Undo);
    assert_eq!(width(&h), 100);
    assert!(h.state().tab().unwrap().doc.artboards().is_empty());
    run_command(&mut h, Command::Redo);
    assert_eq!(width(&h), 264);
}

#[test]
fn artboard_from_layers_wraps_the_page_once() {
    let mut h = with_document(100, 80);
    assert!(Command::ArtboardFromLayers.enabled(h.state()));
    run_command(&mut h, Command::ArtboardFromLayers);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.artboards().len(), 1);
    let a = doc.active_layer().unwrap().props.artboard.unwrap();
    assert_eq!((a.x, a.y, a.w, a.h), (0, 0, 100, 80));
    assert!(!Command::ArtboardFromLayers.enabled(h.state()));
    assert_eq!(pixel(&h, 50, 40), WHITE);
}

#[test]
fn the_artboard_background_can_be_switched_off_in_properties() {
    let mut h = with_document(100, 80);
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Properties);
    run_command(&mut h, Command::NewArtboard);
    assert_eq!(pixel(&h, 200, 40), WHITE);
    h.get_by_role_and_label(Role::ComboBox, "Background")
        .click();
    settle(&mut h);
    h.get_by_label("Transparent").click();
    settle(&mut h);
    assert_eq!(pixel(&h, 200, 40)[3], 0, "transparent now");
}

/// Opens one of the "to Files" windows on an empty folder and runs it.
fn write_all(h: &mut App, command: Command, folder: &str) -> Vec<(String, u32, u32)> {
    let folder = temp_path(folder);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    h.state_mut().picker = Box::new(FixedPicker(folder.clone()));
    run_command(h, command);
    h.get_by_label("Browse…").click();
    settle(h);
    h.get_by_label("Run").click();
    settle(h);
    let mut found: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|f| {
            let path = f.unwrap().path();
            let image = image::open(&path).unwrap();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, image.width(), image.height())
        })
        .collect();
    found.sort();
    found
}

#[test]
fn every_artboard_is_exported_as_its_own_png() {
    let mut h = with_document(60, 40);
    run_command(&mut h, Command::ArtboardFromLayers);
    run_command(&mut h, Command::NewArtboard);
    assert!(Command::ExportArtboards.enabled(h.state()));
    let files = write_all(&mut h, Command::ExportArtboards, "boards");
    assert_eq!(files.len(), 2, "{files:?}");
    for (file, w, height) in &files {
        assert!(
            file.contains("_Artboard ") && file.ends_with(".png"),
            "{file}"
        );
        assert_eq!((*w, *height), (60, 40), "{file}");
    }
}

#[test]
fn layers_go_to_files_trimmed_and_hidden_ones_too() {
    let mut h = with_document(600, 400);
    for (name, rect) in [
        ("Hat", IRect::new(40, 30, 200, 100)),
        ("Shoe/left", IRect::new(300, 200, 120, 90)),
    ] {
        run_command(&mut h, Command::NewLayer);
        let doc = &mut h.state_mut().tab_mut().unwrap().doc;
        let layer = doc.active_layer_mut().unwrap();
        layer.props.name = name.to_owned();
        let count = (rect.w * rect.h) as usize;
        layer.write_canvas8(rect, &vec![[200, 40, 90, 255]; count]);
    }
    let top = h.state().tab().unwrap().doc.active.unwrap();
    let doc = &mut h.state_mut().tab_mut().unwrap().doc;
    doc.layer_mut(top).unwrap().props.visible = false;
    let files = write_all(&mut h, Command::LayersToFiles, "layers");
    let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(files.len(), 3, "{names:?}");
    assert!(names[0].ends_with("_0000_Shoe_left.png"), "{names:?}");
    assert_eq!((files[0].1, files[0].2), (120, 90));
    assert_eq!((files[1].1, files[1].2), (200, 100));
    assert_eq!((files[2].1, files[2].2), (600, 400));
}

#[test]
fn layer_comps_go_to_files() {
    let mut h = with_document(600, 400);
    assert!(!Command::CompsToFiles.enabled(h.state()));
    let doc = &mut h.state_mut().tab_mut().unwrap().doc;
    doc.add_comp("Shown", [true; 3]);
    let id = doc.active.unwrap();
    doc.layer_mut(id).unwrap().props.visible = false;
    doc.add_comp("Hidden", [true; 3]);
    let files = write_all(&mut h, Command::CompsToFiles, "comps");
    let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
    assert!(
        names[0].contains("Shown") && names[1].contains("Hidden"),
        "{names:?}"
    );
}

#[test]
fn export_artboards_is_greyed_out_without_artboards() {
    let h = with_document(60, 40);
    assert!(!Command::ExportArtboards.enabled(h.state()));
}
