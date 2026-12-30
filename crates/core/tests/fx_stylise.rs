//! Oil Paint, Solarize, Trace Contour, Wind, Diffuse, Extrude and Tiles.

#![allow(clippy::unwrap_used)]

use photogon_core::Document;
use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::filter::{self, Filter};

const N: i32 = 61;

fn flat(v: u8) -> Document {
    Document::new(N as u32, N as u32, Some([v, v, v, 255]))
}

fn set(d: &mut Document, x: i32, y: i32, v: u8) {
    d.active_layer_mut()
        .unwrap()
        .pixels
        .set8(x, y, [v, v, v, 255]);
}

fn level(d: &Document, x: i32, y: i32) -> i32 {
    i32::from(d.active_layer().unwrap().pixels.get8(x, y)[0])
}

fn run(d: &mut Document, kind: FxKind, settings: &[(usize, f32)]) {
    let mut fx = Fx::new(kind);
    for &(i, v) in settings {
        fx.values[i] = v;
    }
    let id = d.active.unwrap();
    assert!(filter::apply_to_layer(d, id, Filter::Fx(fx)));
}

fn all(d: &Document) -> Vec<i32> {
    (0..N)
        .flat_map(|y| (0..N).map(move |x| (x, y)))
        .map(|(x, y)| level(d, x, y))
        .collect()
}

/// Dark to the left of x = 30, light from there on.
fn edge() -> Document {
    let mut d = flat(0);
    (0..N).for_each(|y| (30..N).for_each(|x| set(&mut d, x, y, 255)));
    d
}

fn ramp() -> Document {
    let mut d = flat(0);
    (0..N).for_each(|y| (0..N).for_each(|x| set(&mut d, x, y, (x * 4) as u8)));
    d
}

#[test]
fn solarize_inverts_only_the_tones_above_the_threshold() {
    let mut d = flat(0);
    (0..N).for_each(|x| set(&mut d, x, 5, 200));
    (0..N).for_each(|x| set(&mut d, x, 6, 100));
    run(&mut d, FxKind::Solarize, &[]);
    assert_eq!((level(&d, 3, 5), level(&d, 3, 6)), (55, 100));
}

#[test]
fn trace_contour_draws_one_line_on_the_chosen_side_of_an_edge() {
    for (edge_side, line_at) in [(0.0, 29), (1.0, 30)] {
        let mut d = edge();
        run(&mut d, FxKind::TraceContour, &[(0, 128.0), (1, edge_side)]);
        let dark: Vec<i32> = (0..N).filter(|&x| level(&d, x, 20) == 0).collect();
        assert_eq!(dark, vec![line_at], "edge {edge_side}");
        assert_eq!(level(&d, 5, 20), 255);
    }
}

#[test]
fn oil_paint_takes_the_common_tone_and_drops_a_stray_pixel() {
    let mut d = flat(100);
    set(&mut d, 30, 30, 255);
    run(&mut d, FxKind::OilPaint, &[(0, 3.0)]);
    assert_eq!(level(&d, 30, 30), 100);
}

#[test]
fn wind_streaks_stay_on_the_downwind_side_and_within_the_length() {
    let mut right = edge();
    run(&mut right, FxKind::Wind, &[(0, 0.0), (1, 0.0), (2, 12.0)]);
    let changed = |d: &Document, xs: std::ops::Range<i32>, was: i32| {
        xs.flat_map(|x| (0..N).map(move |y| (x, y)))
            .filter(|&(x, y)| level(d, x, y) != was)
            .count()
    };
    assert!(changed(&right, 18..30, 0) > 100);
    assert_eq!(changed(&right, 0..18, 0), 0);
    assert_eq!(changed(&right, 30..N, 255), 0);
    let mut left = edge();
    run(&mut left, FxKind::Wind, &[(0, 0.0), (1, 1.0), (2, 12.0)]);
    assert!(changed(&left, 30..42, 255) > 100);
    assert_eq!(changed(&left, 42..N, 255), 0);
}

#[test]
fn diffuse_darken_and_lighten_only_move_tones_one_way() {
    let original = all(&ramp());
    let mut dark = ramp();
    run(&mut dark, FxKind::Diffuse, &[(0, 1.0)]);
    assert!(all(&dark).iter().zip(&original).all(|(a, b)| a <= b));
    let mut light = ramp();
    run(&mut light, FxKind::Diffuse, &[(0, 2.0)]);
    assert!(all(&light).iter().zip(&original).all(|(a, b)| a >= b));
    assert_ne!(all(&dark), all(&light));
}

#[test]
fn extrude_leans_bright_blocks_over_dark_ones_with_shaded_sides() {
    let mut black = flat(0);
    run(&mut black, FxKind::Extrude, &[]);
    assert!(all(&black).iter().all(|&v| v == 0));
    // Light blocks on the left lean up and left, so their sides show on the
    // right and below, where the neighbour is lower.
    let mut d = flat(0);
    (0..N).for_each(|y| (0..30).for_each(|x| set(&mut d, x, y, 255)));
    run(&mut d, FxKind::Extrude, &[(0, 10.0), (1, 8.0)]);
    let values = all(&d);
    assert!(values.contains(&255), "no lit tops");
    assert!(
        values.iter().any(|v| (150..=156).contains(v)),
        "no shaded sides"
    );
}

#[test]
fn tiles_leave_gaps_filled_as_chosen_and_a_tiny_offset_changes_nothing() {
    let mut d = flat(0);
    run(&mut d, FxKind::Tiles, &[(0, 5.0), (1, 99.0)]);
    let values = all(&d);
    assert!(values.contains(&255), "no white gaps");
    assert!(values.contains(&0), "no tiles");
    let mut same = ramp();
    run(&mut same, FxKind::Tiles, &[(1, 1.0), (2, 3.0)]);
    assert_eq!(all(&same), all(&ramp()));
}
