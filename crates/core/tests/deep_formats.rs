//! 16-bit and floating-point files: PNG, TIFF, OpenEXR and Radiance HDR.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::io::{ExportFormat, export, open};
use photogon_core::{Depth, Document, IRect, Px};

/// A document whose first row is a ramp with `w` distinct values.
fn ramp(depth: Depth, w: u32, top: f32) -> Document {
    let mut doc = Document::new(w, 4, Some(WHITE));
    doc.set_depth(depth);
    let id = doc.active.unwrap();
    let row: Vec<Px> = (0..w)
        .map(|x| {
            let v = x as f32 / (w - 1) as f32 * top;
            [v, 0.5 * v, 0.25 * v, 1.0]
        })
        .collect();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..4 {
        layer.write_canvas(IRect::new(0, y, w as i32, 1), &row);
    }
    doc
}

fn round_trip(doc: &Document, format: ExportFormat) -> (Document, Vec<String>) {
    let dir = std::env::temp_dir().join(format!("photogon-deep-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!(
        "{format:?}-{}.{}",
        doc.depth.bits(),
        format.extension()
    ));
    let notes = export(doc, &path, format).unwrap();
    let loaded = open(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    (loaded.doc, notes)
}

fn pixels(doc: &Document) -> Vec<Px> {
    doc.active_layer().unwrap().read_canvas(doc.canvas())
}

#[test]
fn png_16_bit_keeps_every_level() {
    let src = ramp(Depth::Sixteen, 2000, 1.0);
    let (back, _) = round_trip(&src, ExportFormat::Png);
    assert_eq!(back.depth, Depth::Sixteen);
    assert_eq!(pixels(&back), pixels(&src));
}

#[test]
fn eight_bit_png_stays_eight_bit() {
    let src = ramp(Depth::Eight, 200, 1.0);
    let (back, _) = round_trip(&src, ExportFormat::Png);
    assert_eq!(back.depth, Depth::Eight);
    assert_eq!(pixels(&back), pixels(&src));
}

#[test]
fn tiff_keeps_the_documents_depth() {
    for depth in [Depth::Eight, Depth::Sixteen] {
        let src = ramp(depth, 600, 1.0);
        let (back, _) = round_trip(&src, ExportFormat::Tiff);
        assert_eq!(back.depth, depth);
        assert_eq!(pixels(&back), pixels(&src), "{depth:?}");
    }
}

#[test]
fn tiff_32_bit_keeps_highlights() {
    let src = ramp(Depth::Float, 64, 6.0);
    let (back, _) = round_trip(&src, ExportFormat::Tiff);
    assert_eq!(back.depth, Depth::Float);
    for (a, b) in pixels(&back).iter().zip(pixels(&src)) {
        assert!(
            (a[0] - b[0]).abs() <= b[0].abs() * 1e-4 + 1e-5,
            "{a:?} {b:?}"
        );
    }
}

#[test]
fn exr_round_trips_highlights_and_alpha() {
    let mut src = ramp(Depth::Float, 64, 8.0);
    let id = src.active.unwrap();
    src.layer_mut(id)
        .unwrap()
        .write_canvas(IRect::new(3, 1, 1, 1), &[[0.6, 0.3, 0.1, 0.5]]);
    let (back, _) = round_trip(&src, ExportFormat::Exr);
    assert_eq!(back.depth, Depth::Float);
    let (a, b) = (pixels(&back), pixels(&src));
    for (x, y) in a.iter().zip(&b) {
        for c in 0..4 {
            assert!(
                (x[c] - y[c]).abs() <= y[c].abs() * 1e-3 + 1e-4,
                "{x:?} {y:?}"
            );
        }
    }
    assert!(a.iter().any(|p| p[0] > 5.0), "the highlights survive");
}

#[test]
fn radiance_hdr_is_close_and_warns_about_transparency() {
    let src = ramp(Depth::Float, 64, 5.0);
    let (back, notes) = round_trip(&src, ExportFormat::Hdr);
    assert_eq!(back.depth, Depth::Float);
    assert!(notes.iter().any(|n| n.contains("transparency")));
    for (a, b) in pixels(&back).iter().zip(pixels(&src)) {
        // The shared exponent keeps about 1% of each value.
        assert!(
            (a[0] - b[0]).abs() <= b[0].abs() * 0.02 + 0.01,
            "{a:?} {b:?}"
        );
    }
}

#[test]
fn eight_bit_formats_say_what_they_reduced() {
    let src = ramp(Depth::Sixteen, 64, 1.0);
    let (back, notes) = round_trip(&src, ExportFormat::Jpeg(90));
    assert_eq!(back.depth, Depth::Eight);
    assert!(notes.iter().any(|n| n.contains("16-bit")), "{notes:?}");
    let float = ramp(Depth::Float, 64, 1.0);
    let (_, notes) = round_trip(&float, ExportFormat::Png);
    assert!(notes.iter().any(|n| n.contains("clamped")), "{notes:?}");
}
