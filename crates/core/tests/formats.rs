//! Export then import every flat format.

#![allow(clippy::unwrap_used)]

use photogon_core::color::TRANSPARENT;
use photogon_core::composite::flatten;
use photogon_core::io::{ExportFormat, export, open};
use photogon_core::{Document, IRect};

fn sample() -> Document {
    let mut doc = Document::new(300, 270, Some([200, 40, 40, 255]));
    let layer = doc.active_layer_mut().unwrap();
    let hole = IRect::new(10, 10, 50, 50);
    layer.write_canvas8(hole, &vec![TRANSPARENT; hole.area()]);
    doc
}

fn round_trip(format: ExportFormat) -> Document {
    let dir = std::env::temp_dir().join(format!("photogon-fmt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{format:?}.{}", format.extension()));
    export(&sample(), &path, format).unwrap();
    let loaded = open(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    loaded.doc
}

#[test]
fn png_and_lossless_webp_are_exact() {
    for format in [ExportFormat::Png, ExportFormat::WebpLossless] {
        let doc = round_trip(format);
        assert_eq!((doc.width, doc.height), (300, 270));
        let out = flatten(&doc);
        assert_eq!(out[0], [200, 40, 40, 255], "{format:?}");
        assert_eq!(out[20 * 300 + 20][3], 0, "{format:?}");
    }
}

#[test]
fn jpeg_fills_transparency_with_white() {
    let out = flatten(&round_trip(ExportFormat::Jpeg(95)));
    let hole = out[30 * 300 + 30];
    assert!(hole[0] > 245 && hole[1] > 245 && hole[3] == 255);
    assert!(out[200 * 300 + 200][0].abs_diff(200) < 6);
}

#[test]
fn lossy_webp_is_close() {
    let out = flatten(&round_trip(ExportFormat::WebpLossy(90.0)));
    assert!(out[200 * 300 + 200][0].abs_diff(200) < 10);
    assert!(out[30 * 300 + 30][3] < 10);
}
