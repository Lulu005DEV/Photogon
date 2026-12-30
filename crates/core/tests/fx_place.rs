//! Maximum, Minimum, Offset and Custom.

#![allow(clippy::unwrap_used)]

use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::filter::{self, Filter};
use photogon_core::select::{self, SelectOp};
use photogon_core::{Document, IRect};

const DIM: u32 = 40;

fn black() -> Document {
    Document::new(DIM, DIM, Some([0, 0, 0, 255]))
}

fn set(d: &mut Document, x: i32, y: i32, v: u8) {
    d.active_layer_mut()
        .unwrap()
        .pixels
        .set8(x, y, [v, v, v, 255]);
}

fn run(d: &mut Document, kind: FxKind, settings: &[(usize, f32)]) {
    let mut fx = Fx::new(kind);
    for &(i, v) in settings {
        fx.values[i] = v;
    }
    let id = d.active.unwrap();
    assert!(filter::apply_to_layer(d, id, Filter::Fx(fx)));
}

fn px(d: &Document, x: i32, y: i32) -> [u8; 4] {
    d.active_layer().unwrap().pixels.get8(x, y)
}

fn lit(d: &Document) -> usize {
    (0..DIM as i32)
        .flat_map(|y| (0..DIM as i32).map(move |x| (x, y)))
        .filter(|&(x, y)| px(d, x, y)[0] > 128)
        .count()
}

#[test]
fn maximum_grows_a_bright_dot_and_minimum_shrinks_it_back() {
    let mut d = black();
    set(&mut d, 20, 20, 255);
    run(&mut d, FxKind::Maximum, &[(0, 4.0), (1, 1.0)]);
    // A square of radius 4 is 9 by 9.
    assert_eq!(lit(&d), 81);
    assert_eq!(px(&d, 24, 24)[0], 255);
    assert_eq!(px(&d, 25, 20)[0], 0);
    run(&mut d, FxKind::Minimum, &[(0, 4.0), (1, 1.0)]);
    assert_eq!(lit(&d), 1);
    assert_eq!(px(&d, 20, 20)[0], 255);
}

#[test]
fn roundness_cuts_the_corners_that_squareness_keeps() {
    let mut round = black();
    set(&mut round, 20, 20, 255);
    run(&mut round, FxKind::Maximum, &[(0, 6.0), (1, 0.0)]);
    let mut square = black();
    set(&mut square, 20, 20, 255);
    run(&mut square, FxKind::Maximum, &[(0, 6.0), (1, 1.0)]);
    assert_eq!(px(&square, 26, 26)[0], 255);
    assert_eq!(px(&round, 26, 26)[0], 0);
    // A disc of radius 6 covers 113 pixels; the octagon, which reaches the full radius on the axes, covers about 15% more.
    assert!((100..=135).contains(&lit(&round)), "{}", lit(&round));
    assert!(lit(&round) < lit(&square));
}

#[test]
fn minimum_eats_into_a_bright_block_from_every_side() {
    let mut d = black();
    for y in 10..30 {
        for x in 10..30 {
            set(&mut d, x, y, 255);
        }
    }
    run(&mut d, FxKind::Minimum, &[(0, 3.0), (1, 1.0)]);
    assert_eq!(lit(&d), 14 * 14);
}

fn marked() -> Document {
    let mut d = black();
    set(&mut d, 10, 10, 255);
    d
}

#[test]
fn offset_wraps_around_the_canvas() {
    let mut d = marked();
    run(&mut d, FxKind::Offset, &[(0, 5.0), (1, 3.0), (2, 2.0)]);
    assert_eq!(px(&d, 15, 13)[0], 255);
    assert_eq!(px(&d, 10, 10)[0], 0);
    let mut e = marked();
    run(&mut e, FxKind::Offset, &[(0, -11.0), (1, 0.0), (2, 2.0)]);
    assert_eq!(px(&e, 39, 10)[0], 255, "left edge wraps to the right");
}

#[test]
fn offset_can_leave_transparency_or_repeat_the_edge() {
    let mut open = marked();
    run(&mut open, FxKind::Offset, &[(0, 6.0), (1, 0.0), (2, 0.0)]);
    assert_eq!(px(&open, 3, 20)[3], 0, "uncovered strip is transparent");
    assert_eq!(px(&open, 16, 10)[0], 255);
    let mut edge = marked();
    run(&mut edge, FxKind::Offset, &[(0, 6.0), (1, 0.0), (2, 1.0)]);
    assert_eq!(px(&edge, 3, 20), [0, 0, 0, 255]);
    let mut lit_edge = black();
    set(&mut lit_edge, 0, 20, 255);
    run(
        &mut lit_edge,
        FxKind::Offset,
        &[(0, 6.0), (1, 0.0), (2, 1.0)],
    );
    assert_eq!(px(&lit_edge, 5, 20)[0], 255, "the edge pixel is repeated");
}

#[test]
fn offset_wraps_inside_a_selection_only() {
    let mut d = marked();
    let shape = select::rectangle(IRect::new(0, 0, 20, 20), d.canvas());
    select::apply(&mut d, shape, SelectOp::Replace, 0.0);
    run(&mut d, FxKind::Offset, &[(0, 12.0), (1, 0.0), (2, 2.0)]);
    // 10 + 12 wraps inside the 20 wide selection to 2.
    assert_eq!(px(&d, 2, 10)[0], 255);
    assert_eq!(px(&d, 22, 10)[0], 0);
}

#[test]
fn custom_with_default_settings_changes_nothing_and_a_box_matrix_averages() {
    let mut d = black();
    set(&mut d, 20, 20, 250);
    let before = px(&d, 20, 20);
    run(&mut d, FxKind::Custom, &[]);
    assert_eq!(px(&d, 20, 20), before);
    // A 3 by 3 box of ones, divided by 9, spreads the dot evenly.
    let mut cells = vec![(25, 9.0)];
    for j in 1..4 {
        for i in 1..4 {
            cells.push((j * 5 + i, 1.0));
        }
    }
    run(&mut d, FxKind::Custom, &cells);
    assert_eq!(px(&d, 20, 20)[0], 28);
    assert_eq!(px(&d, 21, 21)[0], 28);
    assert_eq!(px(&d, 22, 20)[0], 0);
}

#[test]
fn custom_offset_lifts_the_result_and_transparency_is_kept() {
    let mut d = Document::new(DIM, DIM, None);
    d.active_layer_mut()
        .unwrap()
        .pixels
        .set8(5, 5, [100, 100, 100, 255]);
    run(&mut d, FxKind::Custom, &[(26, 20.0)]);
    assert_eq!(px(&d, 5, 5)[0], 120);
    assert_eq!(px(&d, 20, 20)[3], 0, "empty pixels stay empty");
}
