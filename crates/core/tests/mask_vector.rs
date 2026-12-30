//! Paths as masks, and what a PSD file keeps of masks and vector masks.

#![allow(clippy::unwrap_used)]

use ag_psd::psd::{
    BezierKnot, BezierPath, BooleanOperation, FillRule, LayerVectorMask, ReadOptions, WriteOptions,
};
use photogon_core::color::WHITE;
use photogon_core::doc::{Anchor, MaskStart, PenPath, SubPath, add_mask};
use photogon_core::io::psd;
use photogon_core::tile::Plane;
use photogon_core::vector::pen;
use photogon_core::{Document, IRect, Layer, LayerId};

/// White background plus a red 40 x 40 layer with a mask: left half hidden.
fn masked() -> (Document, LayerId) {
    let mut doc = Document::new(64, 64, Some(WHITE));
    let rect = IRect::new(8, 8, 40, 40);
    let mut layer = Layer::raster(doc.allocate_id(), "Red");
    layer.write_canvas8(rect, &vec![[255, 0, 0, 255]; rect.area()]);
    let id = doc.insert_top(layer);
    assert!(add_mask(&mut doc, id, MaskStart::RevealAll));
    let layer = doc.layer_mut(id).unwrap();
    let mut plane = Plane::new(255);
    plane.write_rect(IRect::new(0, 0, 28, 64), &vec![0; 28 * 64]);
    layer.mask = Some(plane);
    (doc, id)
}

fn cover(doc: &Document, id: LayerId, x: i32, y: i32) -> u8 {
    doc.layer(id)
        .unwrap()
        .mask_coverage(IRect::new(x, y, 1, 1))
        .unwrap()[0]
}

fn square(a: f32, b: f32) -> PenPath {
    let corner = |x, y| Anchor::corner([x, y]);
    PenPath {
        name: "Path".into(),
        subpaths: vec![SubPath {
            anchors: vec![corner(a, a), corner(b, a), corner(b, b), corner(a, b)],
            closed: true,
            op: None,
        }],
        ..PenPath::default()
    }
}

#[test]
fn a_path_becomes_a_layer_mask_and_narrows_an_existing_one() {
    let mut doc = Document::new(64, 64, Some(WHITE));
    let id = doc.active.unwrap();
    assert!(pen::to_mask(&mut doc, id, &square(10.0, 30.0)));
    assert_eq!(
        (
            cover(&doc, id, 20, 20),
            cover(&doc, id, 40, 40),
            cover(&doc, id, 5, 5)
        ),
        (255, 0, 0)
    );
    assert!(pen::to_mask(&mut doc, id, &square(20.0, 50.0)));
    assert_eq!(
        (
            cover(&doc, id, 15, 15),
            cover(&doc, id, 25, 25),
            cover(&doc, id, 40, 40)
        ),
        (0, 255, 0)
    );
    assert!(
        !pen::to_mask(&mut doc, id, &PenPath::default()),
        "an empty path does nothing"
    );
}

#[test]
fn density_and_feather_survive_psd_and_unlinking_is_reported() {
    let (mut doc, id) = masked();
    {
        let props = &mut doc.layer_mut(id).unwrap().props;
        props.mask_density = 0.6;
        props.mask_feather = 3.5;
    }
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let back = psd::from_bytes(&bytes).unwrap().doc;
    let layer = back.layers().find(|l| l.props.name == "Red").unwrap();
    assert!(
        (layer.props.mask_density - 0.6).abs() < 0.01,
        "{}",
        layer.props.mask_density
    );
    assert!((layer.props.mask_feather - 3.5).abs() < 0.01);
    doc.layer_mut(id).unwrap().props.mask_unlinked = true;
    let (_, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(
        warnings.iter().any(|w| w.contains("unlinked")),
        "{warnings:?}"
    );
}

fn knot(x: f64, y: f64) -> BezierKnot {
    // ag-psd 0.3.0 holds knot positions as fractions of the canvas.
    let (x, y) = (x / 64.0, y / 64.0);
    BezierKnot {
        linked: false,
        points: vec![x, y, x, y, x, y],
    }
}

/// The masked picture's PSD with the vector mask `parts` put on "Red".
fn with_vector_mask(parts: Vec<BezierPath>) -> photogon_core::io::Loaded {
    let (doc, _) = masked();
    let (bytes, _) = psd::to_bytes(&doc).unwrap();
    let mut file = ag_psd::read_psd(
        &bytes,
        &ReadOptions {
            use_image_data: Some(true),
            ..ReadOptions::default()
        },
    )
    .unwrap();
    let target = file
        .children
        .as_mut()
        .unwrap()
        .iter_mut()
        .find(|l| l.additional_info.name.as_deref() == Some("Red"))
        .unwrap();
    target.additional_info.mask = None;
    target.additional_info.vector_mask = Some(LayerVectorMask {
        paths: parts,
        ..LayerVectorMask::default()
    });
    let bytes = ag_psd::write_psd(
        &file,
        &WriteOptions {
            compress: Some(false),
            ..WriteOptions::default()
        },
    );
    psd::from_bytes(&bytes).unwrap()
}

fn part(a: f64, b: f64, operation: Option<BooleanOperation>) -> BezierPath {
    BezierPath {
        open: false,
        operation,
        knots: vec![knot(a, a), knot(b, a), knot(b, b), knot(a, b)],
        fill_rule: FillRule::NonZero,
    }
}

#[test]
fn a_simple_psd_vector_mask_stays_a_path() {
    let loaded = with_vector_mask(vec![part(16.0, 40.0, None)]);
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    let layer = loaded.doc.layers().find(|l| l.props.name == "Red").unwrap();
    assert!(layer.mask.is_none());
    let path = layer.vector_mask_path().unwrap();
    assert_eq!(path.subpaths[0].anchors[2].point, [40.0, 40.0]);
    let at = |x, y| layer.mask_coverage(IRect::new(x, y, 1, 1)).unwrap()[0];
    assert_eq!((at(28, 28), at(10, 10), at(45, 45)), (255, 0, 0));
}

#[test]
fn a_subtracted_psd_vector_mask_stays_a_path_too() {
    let hole = Some(BooleanOperation::Subtract);
    let loaded = with_vector_mask(vec![part(16.0, 40.0, None), part(24.0, 32.0, hole)]);
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    let layer = loaded.doc.layers().find(|l| l.props.name == "Red").unwrap();
    assert_eq!(layer.vector_mask_path().unwrap().subpaths.len(), 2);
    let at = |x, y| layer.mask_coverage(IRect::new(x, y, 1, 1)).unwrap()[0];
    assert_eq!((at(20, 20), at(28, 28), at(10, 10)), (255, 0, 0));
}
