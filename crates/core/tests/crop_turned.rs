//! Cropping with a turned box, and filling the new areas it makes.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::text::FontLibrary;
use photogon_core::transform::{TurnedCrop, crop, crop_turned};
use photogon_core::{Document, IRect, Layer, LayerKind};

const GREY: [u8; 4] = [150, 150, 150, 255];

fn fonts() -> FontLibrary {
    FontLibrary::new(Vec::new())
}

fn grey(w: u32, h: u32) -> Document {
    let mut doc = Document::new(w, h, Some(WHITE));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            layer.pixels.set8(x, y, GREY);
        }
    }
    doc
}

fn at(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    doc.layer(doc.active.unwrap()).unwrap().pixel8(x, y)
}

fn upright(centre: (f64, f64), size: (i32, i32)) -> TurnedCrop {
    TurnedCrop {
        centre,
        size,
        angle: 0.0,
    }
}

#[test]
fn a_box_turned_to_match_a_slanted_line_makes_the_line_level() {
    let theta = 10.0f64.to_radians();
    let mut doc = Document::new(160, 120, Some(WHITE));
    let id = doc.active.unwrap();
    // A dark line three pixels thick through the middle, slanted by 10 degrees.
    for x in 0..160i32 {
        let y = 60.0 + theta.tan() * (f64::from(x) - 80.0);
        for dy in -1..=1 {
            let py = y.round() as i32 + dy;
            doc.layer_mut(id)
                .unwrap()
                .pixels
                .set8(x, py, [0, 0, 0, 255]);
        }
    }
    let turned = TurnedCrop {
        centre: (80.0, 60.0),
        size: (100, 40),
        angle: theta,
    };
    assert!(crop_turned(&mut doc, turned, true, false, &mut fonts()));
    assert_eq!((doc.width, doc.height), (100, 40));
    for x in [5, 50, 94] {
        assert!(at(&doc, x, 20)[0] < 90, "x={x}: {:?}", at(&doc, x, 20));
        assert!(at(&doc, x, 8)[0] > 200, "x={x}: {:?}", at(&doc, x, 8));
    }
}

#[test]
fn an_upright_box_gives_the_same_pixels_as_a_plain_crop() {
    let mut plain = grey(120, 80);
    let id = plain.active.unwrap();
    for x in 30..50 {
        plain
            .layer_mut(id)
            .unwrap()
            .pixels
            .set8(x, 30, [0, 0, 0, 255]);
    }
    let mut turned = plain.clone();
    assert!(crop(&mut plain, IRect::new(20, 10, 60, 50), true));
    let area = upright((50.0, 35.0), (60, 50));
    assert!(crop_turned(&mut turned, area, true, false, &mut fonts()));
    for (x, y) in [(5, 5), (15, 20), (25, 20), (40, 40)] {
        assert_eq!(at(&plain, x, y), at(&turned, x, y), "({x},{y})");
    }
}

#[test]
fn the_new_area_is_what_the_picture_does_not_cover() {
    let area = upright((30.0, 30.0), (100, 60)).new_area(IRect::new(0, 0, 100, 60));
    // The box starts 20 pixels left of the picture.
    assert_eq!(area.get(5, 30), 255);
    assert_eq!(area.get(30, 30), 0);
    assert_eq!(area.get(99, 30), 0);
}

#[test]
fn without_fill_the_new_area_is_empty_and_with_fill_it_matches_the_picture() {
    let area = upright((65.0, 30.0), (130, 60));
    let mut plain = grey(100, 60);
    assert!(crop_turned(&mut plain, area, true, false, &mut fonts()));
    assert_eq!(at(&plain, 115, 30)[3], 0);

    let mut filled = grey(100, 60);
    assert!(crop_turned(&mut filled, area, true, true, &mut fonts()));
    let p = at(&filled, 115, 30);
    assert!(p[3] > 250, "{p:?}");
    assert!((i32::from(p[0]) - 150).abs() < 12, "{p:?}");
    assert_eq!(at(&filled, 50, 30), GREY, "the picture itself is untouched");
}

#[test]
fn the_corners_of_a_straightened_picture_are_filled_on_the_lowest_layer() {
    let mut doc = grey(160, 120);
    let mut top = Layer::new(doc.allocate_id(), "Top", LayerKind::Raster);
    top.pixels.set8(80, 60, [255, 0, 0, 255]);
    doc.insert_top(top);
    let area = TurnedCrop {
        centre: (80.0, 60.0),
        size: (160, 120),
        angle: 8.0f64.to_radians(),
    };
    assert!(crop_turned(&mut doc, area, true, true, &mut fonts()));
    let bottom = doc.root()[0];
    let corner = doc.layer(bottom).unwrap().pixel8(2, 2);
    assert!(corner[3] > 250, "{corner:?}");
    assert!((i32::from(corner[0]) - 150).abs() < 14, "{corner:?}");
    let top_id = doc.root()[1];
    assert_eq!(doc.layer(top_id).unwrap().pixel8(2, 2)[3], 0);
}

#[test]
fn absurd_sizes_are_refused() {
    let mut doc = grey(20, 20);
    assert!(!crop_turned(
        &mut doc,
        upright((10.0, 10.0), (0, 5)),
        true,
        false,
        &mut fonts()
    ));
    assert!(!crop_turned(
        &mut doc,
        upright((10.0, 10.0), (40_000, 5)),
        true,
        false,
        &mut fonts()
    ));
    assert_eq!((doc.width, doc.height), (20, 20));
}

/// The extent of what a layer shows, in canvas coordinates.
fn content(doc: &Document) -> IRect {
    doc.active_layer().unwrap().pixel_bounds()
}

#[test]
fn a_turned_box_as_big_as_the_picture_still_deletes_what_falls_outside() {
    let theta = 8.0f64.to_radians();
    let make = || {
        let mut doc = grey(200, 140);
        // Pixels all over the picture, so turning pushes corners past the canvas.
        let id = doc.active.unwrap();
        for y in 0..140 {
            for x in 0..200 {
                doc.layer_mut(id)
                    .unwrap()
                    .pixels
                    .set8(x, y, [90, 90, 90, 255]);
            }
        }
        doc
    };
    let turned = TurnedCrop {
        centre: (100.0, 70.0),
        size: (200, 140),
        angle: theta,
    };
    let (mut deleted, mut kept) = (make(), make());
    assert!(crop_turned(&mut deleted, turned, true, false, &mut fonts()));
    assert!(crop_turned(&mut kept, turned, false, false, &mut fonts()));
    let canvas = deleted.canvas();
    assert_eq!(canvas, IRect::new(0, 0, 200, 140));
    let inside = content(&deleted);
    assert!(
        inside.x >= 0 && inside.y >= 0 && inside.right() <= 200 && inside.bottom() <= 140,
        "content {inside:?} must stay in the canvas"
    );
    assert!(
        content(&kept).w > 200,
        "with the box off, pixels outside the canvas are kept"
    );
}

#[test]
fn a_background_has_no_clear_corners_after_a_turn() {
    let mut doc = grey(200, 140);
    let id = doc.active.unwrap();
    doc.layer_mut(id).unwrap().props.background = true;
    doc.paper = [10, 200, 30, 255];
    let turned = TurnedCrop {
        centre: (100.0, 70.0),
        size: (200, 140),
        angle: 0.3,
    };
    assert!(crop_turned(&mut doc, turned, true, false, &mut fonts()));
    assert_eq!(at(&doc, 1, 1), [10, 200, 30, 255]);
    assert_eq!(at(&doc, 100, 70), GREY);
}
