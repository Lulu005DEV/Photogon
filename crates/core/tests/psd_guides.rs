//! Guides in PSD files: kept both ways, and checked by psd-tools.

#![allow(clippy::unwrap_used)]

use std::path::Path;

use photogon_core::Document;
use photogon_core::color::WHITE;
use photogon_core::doc::Guide;
use photogon_core::io::psd;

fn guided() -> Document {
    let mut doc = Document::new(120, 90, Some(WHITE));
    let marks = &mut doc.extras.marks;
    marks.add_guide(Guide::vertical(30.0));
    marks.add_guide(Guide::vertical(95.5));
    marks.add_guide(Guide::horizontal(45.0));
    doc
}

#[test]
fn guides_survive_a_psd_round_trip_and_nothing_is_said_about_them() {
    let (bytes, warnings) = psd::to_bytes(&guided()).unwrap();
    assert!(
        !warnings.iter().any(|w| w.to_lowercase().contains("guide")),
        "{warnings:?}"
    );
    let back = psd::from_bytes(&bytes).unwrap();
    assert!(
        !back
            .warnings
            .iter()
            .any(|w| w.to_lowercase().contains("guide")),
        "{:?}",
        back.warnings
    );
    let mut got = back.doc.extras.marks.guides.clone();
    let mut want = guided().extras.marks.guides;
    let key = |g: &Guide| (g.orientation as u8, (g.at * 32.0) as i64);
    got.sort_by_key(key);
    want.sort_by_key(key);
    assert_eq!(got, want);
}

#[test]
fn a_document_without_guides_writes_no_guide_resource() {
    let (bytes, _) = psd::to_bytes(&Document::new(20, 20, Some(WHITE))).unwrap();
    let back = psd::from_bytes(&bytes).unwrap();
    assert!(back.doc.extras.marks.guides.is_empty());
}

/// For `scripts/verify-samples.py`: a PSD with guides, read by psd-tools.
#[test]
fn write_guide_sample() {
    let Some(dir) = std::env::var_os("PHOTOGON_SAMPLE_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    let (bytes, _) = psd::to_bytes(&guided()).unwrap();
    std::fs::write(dir.join("guides.psd"), bytes).unwrap();
}
