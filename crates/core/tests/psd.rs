//! PSD and project round trips.

#![allow(clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::composite::flatten;
use photogon_core::io::{project, psd};
use photogon_core::{Document, IRect, Layer, LayerKind};

fn sample() -> Document {
    let mut doc = Document::new(320, 200, Some([250, 250, 250, 255]));
    let mut square = Layer::raster(doc.allocate_id(), "Square ✓");
    let rect = IRect::new(40, 30, 100, 80);
    square.write_canvas8(rect, &vec![[20, 120, 220, 255]; rect.area()]);
    square.props.opacity = 128.0 / 255.0;
    square.props.blend = BlendMode::Multiply;
    let group = Layer::new(
        doc.allocate_id(),
        "Folder",
        LayerKind::Group {
            children: Vec::new(),
            expanded: false,
        },
    );
    let group_id = doc.insert_top(group);
    doc.insert_at(square, Some(group_id), 0);
    let mut hidden = Layer::raster(doc.allocate_id(), "Hidden");
    hidden.pixels.set8(-5, 3, [1, 2, 3, 200]);
    hidden.props.visible = false;
    doc.insert_top(hidden);
    doc
}

fn assert_same(a: &Document, b: &Document) {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let (rows_a, rows_b) = (a.rows(), b.rows());
    assert_eq!(rows_a.len(), rows_b.len());
    for (ra, rb) in rows_a.iter().zip(&rows_b) {
        let (la, lb) = (a.layer(ra.id).unwrap(), b.layer(rb.id).unwrap());
        assert_eq!(ra.depth, rb.depth);
        assert_eq!(la.props.name, lb.props.name);
        assert_eq!(la.props.visible, lb.props.visible);
        assert_eq!(la.props.blend, lb.props.blend);
        assert!((la.props.opacity - lb.props.opacity).abs() < 0.005);
        assert_eq!(la.pixel_bounds(), lb.pixel_bounds(), "{}", la.props.name);
        let bounds = la.pixel_bounds();
        assert_eq!(la.read_canvas8(bounds), lb.read_canvas8(bounds));
    }
    assert_eq!(flatten(a), flatten(b));
}

#[test]
fn psd_round_trip_keeps_layers_and_groups() {
    let doc = sample();
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(&bytes[..4], b"8BPS");
    let loaded = psd::from_bytes(&bytes).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    assert_same(&doc, &loaded.doc);
}

#[test]
fn project_round_trip_is_exact() {
    let doc = sample();
    let loaded = project::from_bytes(&project::to_bytes(&doc).unwrap()).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    assert_same(&doc, &loaded.doc);
    assert_eq!(loaded.doc.active, doc.active);
}

#[test]
fn damaged_files_are_errors_not_panics() {
    assert!(psd::from_bytes(b"8BPS\0\x01 garbage").is_err());
    assert!(project::from_bytes(b"not a zip").is_err());
    let mut bytes = psd::to_bytes(&sample()).unwrap().0;
    bytes.truncate(bytes.len() / 2);
    assert!(psd::from_bytes(&bytes).is_err());
}

/// Numbers that say the picture is enormous do not make the program ask for
/// that much memory.
#[test]
fn a_size_the_file_cannot_fill_is_damage() {
    let mut bytes = psd::to_bytes(&sample()).unwrap().0;
    // The height and width in the header.
    bytes[14..18].copy_from_slice(&29_999u32.to_be_bytes());
    bytes[18..22].copy_from_slice(&29_999u32.to_be_bytes());
    assert!(psd::from_bytes(&bytes).is_err());
}

#[test]
fn saving_a_selection_to_psd_warns() {
    let mut doc = sample();
    photogon_core::select::select_all(&mut doc);
    let (_, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(
        warnings.iter().any(|w| w.contains("selection")),
        "{warnings:?}"
    );
}
