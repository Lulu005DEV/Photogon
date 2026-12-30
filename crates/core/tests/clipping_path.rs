//! Saved paths and the clipping path in PSD, JPEG and TIFF files.

#![allow(clippy::unwrap_used)]

use photogon_core::Document;
use photogon_core::doc::{Anchor, PenPath, SubPath};
use photogon_core::io::{ExportFormat, MetaKeep, Options, export_with, open};

fn cut_out() -> Document {
    let mut doc = Document::new(600, 400, Some([200, 40, 40, 255]));
    let round = |x: f32, y: f32, (h, v): (f32, f32)| Anchor {
        point: [x, y],
        before: [x - h, y - v],
        after: [x + h, y + v],
    };
    let circle = PenPath {
        subpaths: vec![SubPath {
            anchors: vec![
                round(250.0, 50.0, (83.0, 0.0)),
                round(400.0, 200.0, (0.0, 83.0)),
                round(250.0, 350.0, (-83.0, 0.0)),
                round(100.0, 200.0, (0.0, -83.0)),
            ],
            closed: true,
            ..SubPath::default()
        }],
        ..PenPath::default()
    };
    doc.paths.push(PenPath {
        name: "Other".into(),
        ..circle.clone()
    });
    doc.paths.push(PenPath {
        name: "Größe".into(),
        clipping: Some(1.5),
        ..circle
    });
    doc
}

fn through(doc: &Document, name: &str, format: ExportFormat) -> Document {
    let dir = std::env::temp_dir().join(format!("photogon-clip-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    export_with(doc, &file, format, Options::default()).unwrap();
    let back = open(&file).unwrap().doc;
    std::fs::remove_file(&file).unwrap();
    back
}

fn near(a: &PenPath, b: &PenPath) {
    let points = |p: &PenPath| -> Vec<[f32; 2]> {
        let all = p.subpaths.iter().flat_map(|s| &s.anchors);
        all.map(|a: &Anchor| a.point).collect()
    };
    let (a, b) = (points(a), points(b));
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(&b) {
        assert!((a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01);
    }
}

#[test]
fn a_psd_says_which_path_is_the_clipping_path() {
    let doc = cut_out();
    let (bytes, _) = photogon_core::io::psd::to_bytes(&doc).unwrap();
    let back = photogon_core::io::psd::from_bytes(&bytes).unwrap().doc;
    assert_eq!(back.paths.len(), 2);
    assert_eq!(back.paths[0].clipping, None);
    assert_eq!(back.paths[1].clipping, Some(1.5));
    assert_eq!(back.paths[1].name, "Größe");
}

#[test]
fn jpeg_and_tiff_keep_the_paths() {
    let doc = cut_out();
    for (name, format) in [
        ("a.jpg", ExportFormat::Jpeg(90)),
        ("a.tif", ExportFormat::Tiff),
    ] {
        let back = through(&doc, name, format);
        assert_eq!(back.paths.len(), 2, "{name}");
        assert_eq!(back.paths[0].name, "Other");
        assert_eq!(back.paths[1].clipping, Some(1.5), "{name}");
        near(&back.paths[1], &doc.paths[1]);
    }
}

#[test]
fn an_export_without_metadata_has_no_paths() {
    let doc = cut_out();
    let file = std::env::temp_dir().join(format!("photogon-nopath-{}.jpg", std::process::id()));
    let o = Options {
        metadata: MetaKeep::None,
        ..Options::default()
    };
    export_with(&doc, &file, ExportFormat::Jpeg(90), o).unwrap();
    assert!(open(&file).unwrap().doc.paths.is_empty());
    std::fs::remove_file(&file).unwrap();
}
