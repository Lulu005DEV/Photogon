//! Rotate by any angle, Trim and Reveal All.

#![allow(clippy::unwrap_used)]

use photogon_core::composite::render_display;
use photogon_core::text::FontLibrary;
use photogon_core::transform::{TrimBasis, TrimSides, reveal_all, rotate_image, trim_image};
use photogon_core::{Document, IRect};

const RED: [u8; 4] = [200, 10, 10, 255];
const GREEN: [u8; 4] = [0, 200, 0, 255];

fn fonts() -> FontLibrary {
    FontLibrary::new(Vec::new())
}

fn shown(d: &Document, x: i32, y: i32) -> [u8; 4] {
    render_display(d, IRect::new(x, y, 1, 1))[0]
}

fn block(d: &mut Document, r: IRect) {
    let n = (r.w * r.h) as usize;
    d.active_layer_mut()
        .unwrap()
        .write_canvas8(r, &vec![RED; n]);
}

#[test]
fn a_quarter_turn_swaps_the_sides_exactly() {
    let mut d = Document::new(100, 60, Some([255; 4]));
    block(&mut d, IRect::new(0, 0, 10, 10));
    assert!(rotate_image(&mut d, 90.0, GREEN, &mut fonts()));
    assert_eq!((d.width, d.height), (60, 100));
    // The top left block is now at the top right.
    assert_eq!(shown(&d, 55, 5), RED);
    assert_eq!(shown(&d, 5, 5), [255; 4]);
}

#[test]
fn any_angle_grows_the_canvas_and_fills_the_corners_of_a_background() {
    let mut d = Document::new(100, 100, Some([255; 4]));
    assert!(rotate_image(&mut d, 45.0, GREEN, &mut fonts()));
    assert!((d.width as i32 - 142).abs() <= 1 && (d.height as i32 - 142).abs() <= 1);
    assert_eq!(shown(&d, 0, 0), GREEN, "new corners take the fill color");
    assert_eq!(shown(&d, 71, 71), [255; 4], "the picture is in the middle");
}

#[test]
fn without_a_background_the_new_corners_stay_transparent() {
    let mut d = Document::new(100, 100, None);
    block(&mut d, IRect::new(40, 40, 20, 20));
    assert!(rotate_image(&mut d, 30.0, GREEN, &mut fonts()));
    assert_eq!(shown(&d, 0, 0)[3], 0);
    assert_eq!(shown(&d, d.width as i32 / 2, d.height as i32 / 2), RED);
}

#[test]
fn no_turn_and_absurd_turns_are_refused() {
    let mut d = Document::new(100, 100, None);
    assert!(!rotate_image(&mut d, 0.0, GREEN, &mut fonts()));
    assert!(!rotate_image(&mut d, 360.0, GREEN, &mut fonts()));
    assert!(!rotate_image(&mut d, f64::NAN, GREEN, &mut fonts()));
    assert_eq!((d.width, d.height), (100, 100));
}

#[test]
fn trim_cuts_transparent_edges() {
    let mut d = Document::new(100, 80, None);
    block(&mut d, IRect::new(20, 10, 30, 20));
    assert!(trim_image(&mut d, TrimBasis::Transparent, TrimSides::ALL));
    assert_eq!((d.width, d.height), (30, 20));
    assert_eq!(shown(&d, 0, 0), RED);
    assert_eq!(shown(&d, 29, 19), RED);
    assert!(
        !trim_image(&mut d, TrimBasis::Transparent, TrimSides::ALL),
        "nothing left to trim"
    );
}

#[test]
fn trim_by_corner_colour_and_by_side() {
    let mut d = Document::new(100, 80, Some([255; 4]));
    block(&mut d, IRect::new(20, 10, 30, 20));
    let only = TrimSides {
        top: true,
        left: true,
        bottom: false,
        right: false,
    };
    assert!(trim_image(&mut d, TrimBasis::TopLeft, only));
    assert_eq!((d.width, d.height), (80, 70), "only the top and left went");
    assert_eq!(shown(&d, 0, 0), RED);
    // Trimming by the bottom right pixel finds the same block from the other side.
    let mut e = Document::new(100, 80, Some([255; 4]));
    block(&mut e, IRect::new(20, 10, 30, 20));
    assert!(trim_image(&mut e, TrimBasis::BottomRight, TrimSides::ALL));
    assert_eq!((e.width, e.height), (30, 20));
}

#[test]
fn reveal_all_grows_the_canvas_to_show_what_hangs_over() {
    let mut d = Document::new(100, 100, Some([255; 4]));
    let id = d.active.unwrap();
    d.layer_mut(id).unwrap().props.offset = (0, 0);
    // A second layer reaching 20 pixels past the left and bottom edges.
    let top = d.allocate_id();
    d.insert_top(photogon_core::Layer::new(
        top,
        "Wide",
        photogon_core::LayerKind::Raster,
    ));
    d.layer_mut(top)
        .unwrap()
        .write_canvas8(IRect::new(-20, 80, 60, 40), &[RED; 2400]);
    assert!(reveal_all(&mut d));
    assert_eq!((d.width, d.height), (120, 120));
    // The old canvas moved right by 20; the new block is visible at its place.
    assert_eq!(shown(&d, 5, 110), RED);
    assert_eq!(shown(&d, 60, 10), [255; 4]);
    assert!(!reveal_all(&mut d), "nothing hangs over now");
}
