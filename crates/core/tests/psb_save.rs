//! Saving PSB. Photoshop is not available here, so these tests check the
//! file's header and a round trip through Photogon's own reader (UNTESTED in
//! Photoshop).

#![allow(clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::composite::flatten;
use photogon_core::io::{open, save};
use photogon_core::{Document, IRect, Layer};

fn sample() -> Document {
    let mut doc = Document::new(200, 120, Some([240, 240, 240, 255]));
    let mut square = Layer::raster(doc.allocate_id(), "Square");
    let rect = IRect::new(20, 10, 60, 40);
    square.write_canvas8(rect, &vec![[20, 120, 220, 255]; rect.area()]);
    square.props.opacity = 128.0 / 255.0;
    square.props.blend = BlendMode::Multiply;
    doc.insert_top(square);
    doc
}

fn temp(name: &str) -> std::path::PathBuf {
    // With this set, the files stay for the Python reader check.
    let dir = std::env::var_os("PHOTOGON_SAMPLE_DIR").map_or_else(
        || std::env::temp_dir().join(format!("photogon-psb-{}", std::process::id())),
        Into::into,
    );
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn a_psb_has_the_large_document_header() {
    let (psb, psd) = (temp("a.psb"), temp("a.psd"));
    save(&sample(), &psb).unwrap();
    save(&sample(), &psd).unwrap();
    let version = |path: &std::path::Path| {
        let bytes = std::fs::read(path).unwrap();
        assert_eq!(&bytes[..4], b"8BPS");
        u16::from_be_bytes([bytes[4], bytes[5]])
    };
    assert_eq!(version(&psb), 2, "PSB is version 2");
    assert_eq!(version(&psd), 1);
}

#[test]
fn a_psb_opens_again_with_its_layers() {
    let path = temp("b.psb");
    let doc = sample();
    save(&doc, &path).unwrap();
    let back = open(&path).unwrap().doc;
    assert_eq!((back.width, back.height), (200, 120));
    assert_eq!(back.rows().len(), doc.rows().len());
    let top = back.layers().find(|l| l.props.name == "Square").unwrap();
    assert_eq!(top.props.blend, BlendMode::Multiply);
    assert!(flatten(&back) == flatten(&doc), "the picture changed");
}

#[test]
fn other_extensions_are_still_refused() {
    let err = save(&sample(), &temp("c.tif")).unwrap_err();
    assert!(err.to_string().contains("Export"), "{err}");
}
