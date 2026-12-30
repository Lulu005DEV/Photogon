//! Print size, resolution units, photo metadata and File Info in the UI.

#![allow(clippy::unwrap_used)]

mod common;
use std::sync::Arc;

use common::{FixedPicker, settle, temp_path, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::{Dialog, NewDocument, NewMode};
use photogon::files::FileRequest;
use photogon_core::doc::Metadata;
use photogon_core::io::{self, ExportFormat, Options};
use photogon_core::mode::ColorMode;
use photogon_core::units::Unit;
use photogon_core::{Depth, Document};

fn size_dialog(h: &mut common::App) -> &mut photogon::dialogs::SizeDialog {
    match &mut h.state_mut().dialog {
        Some(Dialog::Size(dialog)) => dialog,
        _ => panic!("the Image Size dialog is not open"),
    }
}

fn undo(h: &mut common::App) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(h);
}

#[test]
fn new_document_dialog_uses_physical_units_resolution_and_depth() {
    let mut h = common::harness();
    h.step();
    h.state_mut().dialog = Some(Dialog::New(Box::new(NewDocument {
        width: 210.0,
        height: 297.0,
        unit: Unit::Millimetres,
        dpi: 300.0,
        depth: Depth::Sixteen,
        ..NewDocument::default()
    })));
    h.step();
    h.step();
    h.get_by_label("Create").click();
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height), (2480, 3508));
    assert_eq!(doc.info.dpi, 300.0);
    assert_eq!(doc.depth, Depth::Sixteen);
    assert_eq!(doc.active_layer().unwrap().pixels.depth(), Depth::Sixteen);
}

#[test]
fn image_size_without_resampling_only_changes_the_printed_size() {
    let mut h = with_document(1000, 500);
    common::run_command(&mut h, Command::ImageSize);
    {
        let d = size_dialog(&mut h);
        d.resample = false;
        d.unit = Unit::Inches;
        d.set_length(5.0, true);
        assert_eq!(d.dpi, 200.0);
    }
    h.step();
    h.step();
    h.get_by_label("OK").click();
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height, doc.info.dpi), (1000, 500, 200.0));
    undo(&mut h);
    assert_eq!(h.state().tab().unwrap().doc.info.dpi, 72.0);
}

#[test]
fn image_size_with_resampling_keeps_the_printed_size() {
    let mut h = with_document(300, 150);
    common::run_command(&mut h, Command::ImageSize);
    size_dialog(&mut h).set_resolution(144.0);
    h.step();
    h.step();
    h.get_by_label("OK").click();
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height, doc.info.dpi), (600, 300, 144.0));
    undo(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height, doc.info.dpi), (300, 150, 72.0));
}

#[test]
fn file_info_lists_resolution_profile_and_metadata() {
    let mut doc = Document::new(2480, 3508, Some([255; 4]));
    doc.info.dpi = 300.0;
    let profile = photogon_core::cms::Profile::display_p3();
    doc.info.icc = Some(profile.bytes().clone());
    doc.info.meta = Arc::new(Metadata {
        xmp: b"<x/>".to_vec(),
        ..Metadata::default()
    });
    let text = photogon::commands::file_info_lines(&doc, "page").join("\n");
    assert!(text.contains("Resolution: 300 pixels/inch"), "{text}");
    assert!(text.contains("21.0 × 29.7 cm"), "{text}");
    let expected = format!(
        "Color profile: {} (embedded, {} bytes)",
        profile.description(),
        profile.bytes().len()
    );
    assert!(text.contains(&expected), "{text}");
    assert!(text.contains("XMP: 4 bytes"), "{text}");
}

#[test]
fn exporting_without_metadata_leaves_it_out() {
    let mut h = with_document(40, 40);
    let tab = {
        let t = h.state_mut().tab_mut().unwrap();
        t.edit("Add metadata", |doc| {
            doc.info.meta = Arc::new(Metadata {
                xmp: b"<x:xmpmeta/>".to_vec(),
                ..Metadata::default()
            });
            doc.info.dpi = 150.0;
        });
        t.id
    };
    for (metadata, kept) in [(true, true), (false, false)] {
        let path = temp_path(&format!("meta-{metadata}.png"));
        h.state_mut().picker = Box::new(FixedPicker(path.clone()));
        h.state_mut().requests.push(FileRequest::Export {
            tab,
            format: ExportFormat::Png,
            options: Options {
                metadata: metadata.into(),
                ..Options::default()
            },
            sizes: Vec::new(),
        });
        settle(&mut h);
        h.step();
        let back = io::open(&path).unwrap().doc;
        assert_eq!(!back.info.meta.xmp.is_empty(), kept, "metadata {metadata}");
        assert_eq!(back.info.dpi, 150.0);
    }
}

#[test]
fn new_document_dialog_can_start_in_another_colour_mode() {
    let mut h = common::harness();
    h.step();
    for (mode, expected) in [
        (NewMode::Gray, ColorMode::Gray),
        (NewMode::Cmyk, ColorMode::Cmyk),
        (NewMode::Lab, ColorMode::Lab),
    ] {
        h.state_mut().dialog = Some(Dialog::New(Box::new(NewDocument {
            width: 64.0,
            height: 48.0,
            mode,
            ..NewDocument::default()
        })));
        h.step();
        h.step();
        h.get_by_label("Create").click();
        settle(&mut h);
        assert_eq!(h.state().tab().unwrap().doc.info.mode, expected);
    }
}
