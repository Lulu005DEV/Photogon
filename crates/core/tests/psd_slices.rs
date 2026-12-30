//! Slices and counts in PSD files, and the warnings for what a PSD cannot hold.

#![allow(clippy::unwrap_used)]

use std::path::Path;

use photogon_core::color::WHITE;
use photogon_core::doc::{Ruler, SliceFormat};
use photogon_core::io::psd;
use photogon_core::{Document, IRect};

fn marked() -> Document {
    let mut doc = Document::new(120, 90, Some(WHITE));
    let canvas = doc.canvas();
    let marks = &mut doc.extras.marks;
    marks.add_slice(IRect::new(10, 10, 50, 30), canvas, SliceFormat::Png);
    marks.add_slice(IRect::new(70, 40, 40, 40), canvas, SliceFormat::Png);
    marks.slices[0].name = "Header".into();
    marks.counts = vec![(20, 20), (30, 60), (90, 15)];
    doc
}

#[test]
fn slices_and_counts_survive_a_psd_round_trip() {
    let doc = marked();
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(
        !warnings.iter().any(|w| w.to_lowercase().contains("slice")),
        "{warnings:?}"
    );
    let back = psd::from_bytes(&bytes).unwrap();
    let marks = &back.doc.extras.marks;
    assert_eq!(marks.slices.len(), 2);
    assert_eq!(marks.slices[0].rect, IRect::new(10, 10, 50, 30));
    assert_eq!(marks.slices[0].name, "Header");
    assert_eq!(marks.slices[1].rect, IRect::new(70, 40, 40, 40));
    assert_eq!(marks.counts, doc.extras.marks.counts);
}

#[test]
fn what_a_psd_cannot_hold_is_said_when_saving() {
    let mut doc = marked();
    doc.extras.marks.slices[1].format = SliceFormat::Jpeg;
    doc.extras.marks.samplers = vec![(5, 5)];
    doc.extras.marks.ruler = Some(Ruler {
        from: (0.0, 0.0),
        to: (10.0, 10.0),
    });
    let (_, warnings) = psd::to_bytes(&doc).unwrap();
    let all = warnings.join("\n");
    for expected in ["Color samplers", "The ruler", "Slice export formats"] {
        assert!(all.contains(expected), "missing {expected:?} in {all}");
    }
}

#[test]
fn a_document_without_marks_says_nothing_about_them() {
    let (_, warnings) = psd::to_bytes(&Document::new(20, 20, Some(WHITE))).unwrap();
    let all = warnings.join("\n").to_lowercase();
    for word in ["slice", "sampler", "ruler", "notes", "count"] {
        assert!(!all.contains(word), "{word}: {all}");
    }
}

/// For `scripts/verify-samples.py`: a PSD with slices, read by psd-tools.
#[test]
fn write_slice_sample() {
    let Some(dir) = std::env::var_os("PHOTOGON_SAMPLE_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    let (bytes, _) = psd::to_bytes(&marked()).unwrap();
    std::fs::write(dir.join("slices.psd"), bytes).unwrap();
}
