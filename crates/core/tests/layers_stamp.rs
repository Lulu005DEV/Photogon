//! Stamp Visible and Stamp Selected: what they show and where they go.

#![allow(clippy::unwrap_used)]

use photogon_core::{Document, IRect, Layer, LayerId};

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn blank() -> Document {
    Document::new(200, 200, None)
}

fn square(doc: &mut Document, rect: IRect, color: [u8; 4]) -> LayerId {
    let mut layer = Layer::raster(doc.allocate_id(), "Square");
    layer.write_canvas8(rect, &vec![color; rect.area()]);
    doc.insert_above_active(layer)
}

#[test]
fn stamp_visible_adds_a_layer_and_changes_nothing_else() {
    let mut d = blank();
    let a = square(&mut d, IRect::new(0, 0, 40, 40), RED);
    let b = square(&mut d, IRect::new(20, 20, 40, 40), BLUE);
    let stamp = d.stamp_visible().unwrap();
    assert_eq!(d.layer_count(), 4, "Layer 1, two squares and the stamp");
    assert!(d.layer(a).is_some() && d.layer(b).is_some());
    assert_eq!(d.root().last(), Some(&stamp));
    let layer = d.layer(stamp).unwrap();
    assert_eq!(layer.read_canvas8(IRect::new(10, 10, 1, 1))[0], RED);
    assert_eq!(layer.read_canvas8(IRect::new(30, 30, 1, 1))[0], BLUE);
    assert!(d.stamp_layers(&[]).is_none());
}

#[test]
fn a_stamp_goes_right_above_the_layers_it_was_made_of() {
    let mut d = blank();
    let a = square(&mut d, IRect::new(0, 0, 40, 40), RED);
    let b = square(&mut d, IRect::new(20, 20, 40, 40), BLUE);
    let of_a = d.stamp_layers(&[a]).unwrap();
    let place = |d: &Document, id| d.root().iter().position(|&i| i == id).unwrap();
    assert_eq!(place(&d, of_a), place(&d, a) + 1);
    assert_eq!(place(&d, b), place(&d, of_a) + 1);
    d.active = Some(a);
    let all = d.stamp_visible().unwrap();
    assert_eq!(place(&d, all), place(&d, a) + 1);
    let all = d.layer(all).unwrap();
    assert_eq!(all.read_canvas8(IRect::new(30, 30, 1, 1))[0], BLUE);
}
