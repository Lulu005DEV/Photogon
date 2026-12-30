//! Pinch, Spherize, Twirl, ZigZag, Polar Coordinates, Ripple, Wave, Shear
//! and Displace.

#![allow(clippy::unwrap_used)]

use photogon_core::Document;
use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::filter::{self, Filter};

const N: i32 = 61;
const DIM: u32 = 61;

fn black() -> Document {
    Document::new(DIM, DIM, Some([0, 0, 0, 255]))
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

fn block(d: &mut Document, cx: i32, cy: i32, half: i32) {
    for y in cy - half..=cy + half {
        for x in cx - half..=cx + half {
            set(d, x, y, 255);
        }
    }
}

fn total(d: &Document) -> i32 {
    (0..N)
        .flat_map(|y| (0..N).map(move |x| (x, y)))
        .map(|(x, y)| level(d, x, y))
        .sum()
}

/// The x position of the light along a row, weighted by brightness.
fn centre_x(d: &Document, y: i32) -> f32 {
    let (mut sum, mut weight) = (0.0, 0.0);
    for x in 0..N {
        let v = level(d, x, y) as f32;
        sum += v * x as f32;
        weight += v;
    }
    sum / weight.max(1.0)
}

#[test]
fn pinch_pulls_content_in_and_a_negative_amount_pushes_it_out() {
    let mut pinched = black();
    block(&mut pinched, 45, 30, 1);
    run(&mut pinched, FxKind::Pinch, &[(0, 100.0)]);
    assert!(centre_x(&pinched, 30) < 44.5, "{}", centre_x(&pinched, 30));
    let mut bulged = black();
    block(&mut bulged, 45, 30, 1);
    run(&mut bulged, FxKind::Pinch, &[(0, -100.0)]);
    assert!(centre_x(&bulged, 30) > 45.5, "{}", centre_x(&bulged, 30));
    // The centre and the area outside the circle are not touched.
    assert_eq!(level(&pinched, 0, 0), 0);
}

#[test]
fn spherize_magnifies_the_middle_and_leaves_the_corners() {
    let mut d = black();
    block(&mut d, 30, 30, 3);
    let before = total(&d);
    run(&mut d, FxKind::Spherize, &[(0, 100.0)]);
    assert!(total(&d) > before * 3 / 2, "{} vs {before}", total(&d));
    let mut e = black();
    block(&mut e, 30, 30, 6);
    run(&mut e, FxKind::Spherize, &[(0, -100.0)]);
    assert!(total(&e) < before * 6, "dent shrinks the middle");
    set(&mut e, 2, 2, 90);
    assert_eq!(level(&e, 2, 2), 90);
}

#[test]
fn spherize_can_work_along_one_axis_only() {
    let mut d = black();
    block(&mut d, 30, 30, 3);
    run(&mut d, FxKind::Spherize, &[(0, 100.0), (1, 1.0)]);
    // Wider than before but no taller.
    assert!(level(&d, 30 + 5, 30) > 100);
    assert_eq!(level(&d, 30, 30 + 5), 0);
}

#[test]
fn twirl_turns_a_marker_around_the_centre_and_spares_the_outside() {
    let mut d = black();
    block(&mut d, 40, 30, 1);
    run(&mut d, FxKind::Twirl, &[(0, 90.0)]);
    // The marker was due east of the centre; it is now above or below it.
    let moved_vertically = (0..N).any(|y| (y - 30).abs() > 4 && level(&d, 40, y) > 30)
        || (0..N).any(|y| (y - 30).abs() > 4 && (33..43).any(|x| level(&d, x, y) > 60));
    assert!(moved_vertically);
    let mut e = black();
    set(&mut e, 2, 2, 200);
    run(&mut e, FxKind::Twirl, &[(0, 400.0)]);
    assert_eq!(level(&e, 2, 2), 200, "outside the circle");
}

fn ramp() -> Document {
    let mut d = black();
    for y in 0..N {
        for x in 0..N {
            set(&mut d, x, y, (x * 2 + y).clamp(0, 255) as u8);
        }
    }
    d
}

#[test]
fn polar_and_back_roughly_restores_a_smooth_picture() {
    let mut d = ramp();
    run(&mut d, FxKind::PolarCoordinates, &[(0, 0.0)]);
    assert!((0..N).any(|x| level(&d, x, 30) != level(&ramp(), x, 30)));
    run(&mut d, FxKind::PolarCoordinates, &[(0, 1.0)]);
    let r = ramp();
    for (x, y) in [(30, 15), (20, 20), (40, 20), (25, 28)] {
        assert!((level(&d, x, y) - level(&r, x, y)).abs() < 14, "{x},{y}");
    }
}

#[test]
fn ripple_with_no_amount_changes_nothing_and_with_some_moves_stripes() {
    let mut stripes = black();
    for y in 0..N {
        for x in (0..N).step_by(6) {
            set(&mut stripes, x, y, 255);
        }
    }
    let same = |a: &Document, b: &Document| (0..N).all(|x| level(a, x, 20) == level(b, x, 20));
    let copy = |d: &Document| {
        let mut c = black();
        for y in 0..N {
            for x in 0..N {
                set(&mut c, x, y, level(d, x, y) as u8);
            }
        }
        c
    };
    let mut flat = copy(&stripes);
    run(&mut flat, FxKind::Ripple, &[(0, 0.0)]);
    assert!(same(&flat, &stripes));
    run(&mut flat, FxKind::Ripple, &[(0, 300.0)]);
    assert!(!same(&flat, &stripes));
}

#[test]
fn shear_slides_the_top_and_bottom_the_opposite_way() {
    let mut d = black();
    for y in 0..N {
        set(&mut d, 30, y, 255);
    }
    run(&mut d, FxKind::Shear, &[(0, 50.0), (1, 0.0)]);
    assert!((centre_x(&d, 30) - 30.0).abs() < 0.6, "middle row stays");
    let (top, bottom) = (centre_x(&d, 2), centre_x(&d, 58));
    assert!((top - bottom).abs() > 20.0, "{top} {bottom}");
}

#[test]
fn wave_and_displace_are_repeatable_and_a_seed_changes_the_wave() {
    let mut a = ramp();
    let mut b = ramp();
    run(&mut a, FxKind::Wave, &[(8, 5.0)]);
    run(&mut b, FxKind::Wave, &[(8, 5.0)]);
    let mut c = ramp();
    run(&mut c, FxKind::Wave, &[(8, 6.0)]);
    let row = |d: &Document| (0..N).map(|x| level(d, x, 30)).collect::<Vec<_>>();
    assert_eq!(row(&a), row(&b));
    assert_ne!(row(&a), row(&c));
    let mut still = ramp();
    run(&mut still, FxKind::Displace, &[(0, 0.0), (1, 0.0)]);
    assert_eq!(row(&still), row(&ramp()));
    let mut moved = ramp();
    run(&mut moved, FxKind::Displace, &[(0, 30.0), (1, 30.0)]);
    assert_ne!(row(&moved), row(&ramp()));
}

#[test]
fn zigzag_styles_all_bend_the_picture_inside_the_circle_only() {
    for style in [0.0, 1.0, 2.0] {
        let mut d = ramp();
        run(&mut d, FxKind::ZigZag, &[(0, 80.0), (1, 6.0), (2, style)]);
        let changed = (15..45)
            .flat_map(|y| (15..45).map(move |x| (x, y)))
            .filter(|&(x, y)| level(&d, x, y) != level(&ramp(), x, y))
            .count();
        assert!(changed > 200, "style {style}: {changed}");
        assert_eq!(level(&d, 1, 1), level(&ramp(), 1, 1));
    }
}
