//! Artboards: pages that share one canvas.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::composite::render_display;
use photogon_core::io::{project, psd};
use photogon_core::{Document, IRect, Layer, LayerId};

const RED: [u8; 4] = [255, 0, 0, 255];

fn px(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    render_display(doc, IRect::new(x, y, 1, 1))[0]
}

fn red_square(doc: &mut Document, rect: IRect) -> LayerId {
    let mut layer = Layer::raster(doc.allocate_id(), "Red");
    layer.write_canvas8(rect, &vec![RED; rect.area()]);
    doc.insert_top(layer)
}

/// A 100 × 100 page and an artboard beside it with a square that overhangs.
fn two_boards() -> (Document, LayerId, LayerId) {
    let mut doc = Document::new(100, 100, Some(WHITE));
    let board = doc.new_artboard(50, 50);
    let square = red_square(&mut doc, IRect::new(150, 10, 40, 20));
    doc.move_layer(square, Some(board), 0);
    (doc, board, square)
}

#[test]
fn a_new_artboard_goes_beside_the_others_and_the_canvas_grows() {
    let mut doc = Document::new(100, 100, Some(WHITE));
    let first = doc.new_artboard(50, 50);
    let a = doc.layer(first).unwrap().props.artboard.unwrap();
    assert_eq!((a.x, a.y, a.w, a.h), (164, 0, 50, 50));
    assert_eq!((doc.width, doc.height), (214, 100));
    let second = doc.new_artboard(30, 30);
    let b = doc.layer(second).unwrap().props.artboard.unwrap();
    assert_eq!(b.x, 214 + 64);
    assert_eq!(doc.width, 278 + 30);
    assert_eq!(doc.artboards(), vec![first, second]);
}

#[test]
fn an_artboard_shows_its_background_and_hides_what_overhangs() {
    let (doc, _, _) = two_boards();
    assert_eq!(px(&doc, 170, 20), RED, "inside the artboard");
    assert_eq!(px(&doc, 200, 40), WHITE, "the artboard's background");
    // The square runs from 150, but the artboard starts at 164.
    assert_eq!(px(&doc, 160, 20)[3], 0, "outside every artboard is empty");
    assert_eq!(px(&doc, 20, 20), WHITE, "the original page is untouched");
}

#[test]
fn a_transparent_artboard_lets_nothing_but_its_contents_through() {
    let (mut doc, board, _) = two_boards();
    doc.layer_mut(board)
        .unwrap()
        .props
        .artboard
        .as_mut()
        .unwrap()
        .background = None;
    assert_eq!(px(&doc, 200, 40)[3], 0);
    assert_eq!(px(&doc, 170, 20), RED);
}

#[test]
fn artboard_from_layers_makes_the_whole_page_one() {
    let mut doc = Document::new(80, 60, Some(WHITE));
    let square = red_square(&mut doc, IRect::new(10, 10, 20, 20));
    let background = doc.root()[0];
    let board = doc.artboard_from_layers(&[background, square]).unwrap();
    let a = doc.layer(board).unwrap().props.artboard.unwrap();
    assert_eq!((a.x, a.y, a.w, a.h), (0, 0, 80, 60));
    assert_eq!(doc.layer(board).unwrap().children().len(), 2);
    assert_eq!(px(&doc, 15, 15), RED);
    assert_eq!(px(&doc, 70, 50), WHITE);
}

#[test]
fn exporting_an_artboard_gives_a_picture_of_just_that_page() {
    let (doc, board, _) = two_boards();
    let page = doc.artboard_document(board).unwrap();
    assert_eq!((page.width, page.height), (50, 50));
    assert_eq!(px(&page, 10, 15), RED);
    assert_eq!(px(&page, 40, 40), WHITE);
    // The square started 14 pixels left of the artboard; that part is gone.
    assert_eq!(px(&page, 0, 15), RED);
    assert_eq!(px(&page, 30, 15), WHITE, "past the square's right edge");
}

#[test]
fn the_project_file_keeps_artboards() {
    let (doc, board, _) = two_boards();
    let back = project::from_bytes(&project::to_bytes(&doc).unwrap())
        .unwrap()
        .doc;
    assert_eq!(
        back.layer(board).unwrap().props.artboard,
        doc.layer(board).unwrap().props.artboard
    );
    assert_eq!(px(&back, 170, 20), RED);
}

#[test]
fn a_psd_keeps_the_artboard_rectangle_and_background() {
    let (mut doc, board, _) = two_boards();
    doc.layer_mut(board)
        .unwrap()
        .props
        .artboard
        .as_mut()
        .unwrap()
        .background = Some([10, 200, 30, 255]);
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    if let Ok(path) = std::env::var("PHOTOGON_DUMP_ARTBOARD") {
        std::fs::write(path, &bytes).unwrap();
    }
    assert!(warnings.is_empty(), "{warnings:?}");
    let back = psd::from_bytes(&bytes).unwrap().doc;
    let found = back.artboards();
    assert_eq!(found.len(), 1);
    let a = back.layer(found[0]).unwrap().props.artboard.unwrap();
    assert_eq!((a.x, a.y, a.w, a.h), (164, 0, 50, 50));
    assert_eq!(a.background, Some([10, 200, 30, 255]));
}
