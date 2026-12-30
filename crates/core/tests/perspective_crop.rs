//! Perspective Crop: four corners stretched into a straight rectangle.

#![allow(clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::color::WHITE;
use photogon_core::doc::ShapeSpec;
use photogon_core::text::FontLibrary;
use photogon_core::tile::Plane;
use photogon_core::transform::{Quad, perspective_crop, straight_size};
use photogon_core::{Document, IRect, Layer, LayerKind};

/// The size of the result.
fn crop(doc: &mut Document, quad: &Quad) -> Option<(i32, i32)> {
    let mut fonts = FontLibrary::new(Vec::new());
    perspective_crop(doc, quad, &mut fonts).map(|_| (doc.width as i32, doc.height as i32))
}

fn white(w: u32, h: u32) -> Document {
    Document::new(w, h, Some(WHITE))
}

fn at(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    doc.layer(doc.active.unwrap()).unwrap().pixel8(x, y)
}

#[test]
fn a_plain_rectangle_is_cut_out_unchanged() {
    let mut doc = white(200, 150);
    let id = doc.active.unwrap();
    for y in 0..150i32 {
        for x in 0..200i32 {
            let v = [(x % 256) as u8, (y % 256) as u8, 90, 255];
            doc.layer_mut(id).unwrap().pixels.set8(x, y, v);
        }
    }
    let quad: Quad = [(20.0, 10.0), (120.0, 10.0), (120.0, 80.0), (20.0, 80.0)];
    assert_eq!(crop(&mut doc, &quad), Some((100, 70)));
    assert_eq!((doc.width, doc.height), (100, 70));
    for (x, y) in [(0, 0), (10, 20), (50, 35), (99, 69)] {
        let want = [((20 + x) % 256) as u8, ((10 + y) % 256) as u8, 90, 255];
        let got = at(&doc, x, y);
        for k in 0..3 {
            assert!(
                (i32::from(got[k]) - i32::from(want[k])).abs() <= 1,
                "({x},{y}) {got:?} vs {want:?}"
            );
        }
    }
}

#[test]
fn a_trapezoid_is_straightened_with_true_perspective() {
    let mut doc = white(200, 150);
    let id = doc.active.unwrap();
    // A dark line at y = 51: halfway down the trapezoid once perspective is
    // accounted for (an affine stretch would put it much higher up).
    for y in 50..52 {
        for x in 0..200 {
            doc.layer_mut(id).unwrap().pixels.set8(x, y, [0, 0, 0, 255]);
        }
    }
    let quad: Quad = [(50.0, 20.0), (150.0, 20.0), (180.0, 100.0), (20.0, 100.0)];
    assert_eq!(straight_size(&quad), (130, 85));
    assert_eq!(crop(&mut doc, &quad), Some((130, 85)));
    assert!(at(&doc, 65, 42)[0] < 120, "{:?}", at(&doc, 65, 42));
    assert!(at(&doc, 65, 30)[0] > 220);
    assert!(at(&doc, 65, 55)[0] > 220);
}

#[test]
fn every_layer_is_made_straight_by_itself() {
    let mut doc = white(100, 100);
    let mut top = Layer::new(doc.allocate_id(), "Top", LayerKind::Raster);
    top.pixels.set8(30, 30, [255, 0, 0, 255]);
    // Somewhere else on the canvas, with a mask that hides its right half.
    top.props.offset = (5, 0);
    let mut mask = Plane::new(255u8);
    for y in 0..100 {
        for x in 45..95 {
            mask.set(x, y, 0);
        }
    }
    top.mask = Some(mask);
    top.props.blend = BlendMode::Multiply;
    let top = doc.insert_top(top);
    let mut selection = Plane::new(0u8);
    selection.set(5, 5, 255);
    doc.selection = Some(selection);
    let quad: Quad = [(20.0, 20.0), (80.0, 20.0), (80.0, 80.0), (20.0, 80.0)];
    assert!(crop(&mut doc, &quad).is_some());
    assert_eq!(doc.root().len(), 2);
    assert!(doc.selection.is_none());
    let layer = doc.layer(top).unwrap();
    assert_eq!(layer.props.blend, BlendMode::Multiply);
    assert_eq!(layer.pixels.get8(15, 10), [255, 0, 0, 255]);
    let mask = layer.mask.as_ref().unwrap();
    assert_eq!((mask.get(29, 30), mask.get(30, 30)), (255, 0));
    let lowest = doc.layer(doc.root()[0]).unwrap();
    assert_eq!(lowest.pixels.get8(10, 10), WHITE, "it is still below");
}

#[test]
fn shapes_stay_shapes_and_smart_objects_stay_smart() {
    let mut doc = white(200, 200);
    let spec = ShapeSpec {
        width: 60.0,
        height: 60.0,
        fill: Some([0, 0, 255, 255]),
        transform: [1.0, 0.0, 0.0, 1.0, 70.0, 70.0],
        ..ShapeSpec::default()
    };
    let shape = Layer::new(doc.allocate_id(), "Box", LayerKind::Shape(Box::new(spec)));
    let shape = doc.insert_top(shape);
    let mut picture = Layer::raster(doc.allocate_id(), "Smart");
    let green = vec![[0, 160, 0, 255]; 20 * 20];
    picture.write_canvas8(IRect::new(140, 140, 20, 20), &green);
    let picture = doc.insert_top(picture);
    let made = doc.convert_all_to_smart(&[picture]).unwrap();
    // A trapezoid: narrow above, wide below.
    let quad: Quad = [(50.0, 20.0), (150.0, 20.0), (190.0, 180.0), (10.0, 180.0)];
    let (w, h) = crop(&mut doc, &quad).unwrap();
    assert!(matches!(
        doc.layer(shape).unwrap().props.kind,
        LayerKind::Shape(_)
    ));
    assert!(matches!(
        doc.layer(made).unwrap().props.kind,
        LayerKind::Smart(_)
    ));
    let px = photogon_core::composite::flatten(&doc);
    let at = |x: i32, y: i32| px[(y * w + x) as usize];
    // The middle line of the picture stays in the middle.
    assert_eq!(at(w / 2, h / 2 + 10)[2], 255);
    let green = px.iter().filter(|p| p[1] > 140 && p[0] < 60).count();
    assert!(green > 200, "{green}");
}

#[test]
fn a_twisted_or_flat_quad_is_refused_and_nothing_changes() {
    let mut doc = white(100, 100);
    let bowtie: Quad = [(10.0, 10.0), (90.0, 90.0), (90.0, 10.0), (10.0, 90.0)];
    let flat: Quad = [(10.0, 10.0), (50.0, 10.0), (90.0, 10.0), (60.0, 10.0)];
    assert_eq!(crop(&mut doc, &bowtie), None);
    assert_eq!(crop(&mut doc, &flat), None);
    assert_eq!((doc.width, doc.height), (100, 100));
    assert_eq!(doc.root().len(), 1);
}

#[test]
fn corners_outside_the_picture_leave_transparent_edges() {
    let mut doc = white(100, 100);
    let quad: Quad = [(-20.0, 10.0), (60.0, 10.0), (60.0, 60.0), (-20.0, 60.0)];
    assert_eq!(crop(&mut doc, &quad), Some((80, 50)));
    assert_eq!(at(&doc, 5, 25)[3], 0);
    assert_eq!(at(&doc, 60, 25), WHITE);
}
