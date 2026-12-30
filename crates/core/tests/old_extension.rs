//! The project extension is `.photogon`; the `.lamina` of version 0.1.0 still
//! opens and saves.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use photogon_core::Document;
use photogon_core::io;

const OLD_PROJECT: &[u8] = include_bytes!("fixtures/project-0.1.0.lamina");

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-ext-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn both_extensions_are_projects_and_other_files_are_not() {
    for name in ["a.photogon", "a.PHOTOGON", "a.lamina", "a.Lamina"] {
        assert!(io::is_project(&PathBuf::from(name)), "{name}");
    }
    for name in ["a.psd", "a.png", "a", "a.photogon-tmp"] {
        assert!(!io::is_project(&PathBuf::from(name)), "{name}");
    }
}

#[test]
fn an_old_file_opens_and_matches_the_same_project_saved_as_new() {
    let old = temp("old.lamina");
    std::fs::write(&old, OLD_PROJECT).unwrap();
    let loaded = io::open(&old).unwrap();
    let new = temp("new.photogon");
    io::save(&loaded.doc, &new).unwrap();
    let again = io::open(&new).unwrap();
    assert_eq!((again.doc.width, again.doc.height), (64, 48));
    assert_eq!(again.doc.layer_count(), loaded.doc.layer_count());
    // The same bytes go into either extension.
    let back = temp("back.lamina");
    io::save(&again.doc, &back).unwrap();
    assert_eq!(
        std::fs::read(&back).unwrap().len(),
        std::fs::read(&new).unwrap().len()
    );
}

#[test]
fn saving_to_a_name_with_no_layers_format_is_still_refused() {
    let doc = Document::new(4, 4, Some([255; 4]));
    let err = io::save(&doc, &temp("flat.png")).unwrap_err();
    assert!(err.to_string().contains("Export"), "{err}");
}
