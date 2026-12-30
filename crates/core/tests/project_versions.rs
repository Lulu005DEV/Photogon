//! The project file format across versions.

#![allow(clippy::unwrap_used)]

use std::io::{Cursor, Read, Write};

use photogon_core::Document;
use photogon_core::io::project;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// Written by the real 0.1.0 program, then called Lamina (format version 1).
const FROM_0_1_0: &[u8] = include_bytes!("fixtures/project-0.1.0.lamina");

#[test]
fn a_project_saved_by_0_1_0_still_opens() {
    let loaded = project::from_bytes(FROM_0_1_0).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    let doc = &loaded.doc;
    assert_eq!((doc.width, doc.height), (64, 48));
    let names: Vec<String> = doc.layers().map(|l| l.props.name.clone()).collect();
    for expected in ["Red square", "Folder", "Blue inside", "Hue"] {
        assert!(
            names.iter().any(|n| n == expected),
            "{expected} missing from {names:?}"
        );
    }
    let red = doc.layers().find(|l| l.props.name == "Red square").unwrap();
    assert!((red.props.opacity - 0.5).abs() < 1e-3);
    assert_eq!(red.props.effects.drop_shadow.len(), 1);
    assert!(red.mask.is_some(), "the mask came through");
    // Fields that did not exist in 0.1.0 take their defaults.
    assert!(
        doc.layers()
            .all(|l| !l.props.locks.any() && l.props.link == 0 && l.props.label == 0)
    );
    assert_eq!(
        red.read_canvas8(photogon_core::IRect::new(10, 10, 1, 1))[0],
        [255, 0, 0, 255]
    );
}

#[test]
fn an_opened_0_1_0_project_can_be_saved_again_in_the_new_format() {
    let doc = project::from_bytes(FROM_0_1_0).unwrap().doc;
    let again = project::from_bytes(&project::to_bytes(&doc).unwrap()).unwrap();
    assert_eq!(again.doc.layer_count(), doc.layer_count());
    assert!(again.warnings.is_empty());
}

fn manifest_version(bytes: &[u8]) -> u64 {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut json = String::new();
    zip.by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut json)
        .unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["version"].as_u64().unwrap()
}

#[test]
fn new_projects_say_version_10() {
    let bytes = project::to_bytes(&Document::new(8, 8, None)).unwrap();
    assert_eq!(manifest_version(&bytes), 10);
    assert_eq!(
        manifest_version(FROM_0_1_0),
        1,
        "the fixture really is a 0.1.0 file"
    );
}

#[test]
fn a_project_from_a_newer_version_is_refused_with_a_clear_message() {
    // Rewrite the manifest of a real file with a version from the future.
    let mut zip = ZipArchive::new(Cursor::new(FROM_0_1_0)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name == "manifest.json" {
            let mut value: serde_json::Value = serde_json::from_slice(&data).unwrap();
            value["version"] = 99.into();
            data = serde_json::to_vec(&value).unwrap();
        }
        out.start_file(name, SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    let bytes = out.finish().unwrap().into_inner();
    let error = project::from_bytes(&bytes).err().unwrap().to_string();
    assert!(error.contains("newer version"), "{error}");
}
