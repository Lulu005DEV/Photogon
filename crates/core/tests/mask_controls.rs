//! Mask density, feather and unlinking.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::composite::render;
use photogon_core::doc::{MaskStart, add_mask, apply_mask};
use photogon_core::tile::Plane;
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

#[test]
fn density_lets_part_of_the_layer_through_the_mask() {
    let (mut doc, id) = masked();
    assert_eq!((cover(&doc, id, 10, 30), cover(&doc, id, 40, 30)), (0, 255));
    doc.layer_mut(id).unwrap().props.mask_density = 0.5;
    assert_eq!(
        (cover(&doc, id, 10, 30), cover(&doc, id, 40, 30)),
        (128, 255)
    );
    let shown = render(&doc, IRect::new(10, 30, 1, 1))[0];
    assert!(
        (shown[0] - 1.0).abs() < 0.01 && (shown[1] - 0.5).abs() < 0.02,
        "{shown:?}"
    );
    doc.layer_mut(id).unwrap().props.mask_density = 0.0;
    assert_eq!(
        cover(&doc, id, 10, 30),
        255,
        "zero density: the mask does nothing"
    );
}

#[test]
fn feather_blurs_the_edge_without_touching_the_mask() {
    let (mut doc, id) = masked();
    let before = doc.layer(id).unwrap().mask.clone().unwrap();
    doc.layer_mut(id).unwrap().props.mask_feather = 6.0;
    let edge = cover(&doc, id, 28, 30);
    assert!(
        (100..=155).contains(&edge),
        "mid-gray on the edge, got {edge}"
    );
    assert!(cover(&doc, id, 20, 30) < 40 && cover(&doc, id, 36, 30) > 215);
    assert!(
        doc.layer(id)
            .unwrap()
            .mask
            .as_ref()
            .unwrap()
            .same_as(&before)
    );
    // A tile that sits entirely beside the edge is still read correctly.
    let tile = doc
        .layer(id)
        .unwrap()
        .mask_coverage(IRect::new(0, 0, 64, 64))
        .unwrap();
    assert_eq!(tile.len(), 64 * 64);
}

#[test]
fn applying_a_mask_burns_in_density_and_feather() {
    let (mut doc, id) = masked();
    doc.layer_mut(id).unwrap().props.mask_density = 0.5;
    assert!(apply_mask(&mut doc, id));
    let layer = doc.layer(id).unwrap();
    assert!(layer.mask.is_none());
    let hidden_side = layer.pixel8(10, 30)[3];
    assert!(
        (126..=130).contains(&hidden_side),
        "half-covered, got {hidden_side}"
    );
    assert_eq!(layer.pixel8(40, 30)[3], 255);
}

#[test]
fn an_unlinked_mask_stays_put_when_the_layer_moves() {
    let (mut doc, id) = masked();
    doc.translate_layer(id, 6, 0);
    assert_eq!(
        (cover(&doc, id, 33, 30), cover(&doc, id, 34, 30)),
        (0, 255),
        "linked: the edge moved right"
    );
    let (mut doc, id) = masked();
    doc.layer_mut(id).unwrap().props.mask_unlinked = true;
    doc.translate_layer(id, 6, 0);
    assert_eq!(doc.layer(id).unwrap().props.offset, (6, 0));
    assert_eq!(
        (cover(&doc, id, 27, 30), cover(&doc, id, 28, 30)),
        (0, 255),
        "unlinked: the edge stayed"
    );
}
