//! Field, Iris, Tilt-Shift, Spin and Path blur (all basic).

#![allow(clippy::unwrap_used)]

use photogon_core::Document;
use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::filter::{self, Filter};

const N: i32 = 120;

/// Vertical black and white stripes, 4 pixels wide.
fn stripes() -> Document {
    let mut d = Document::new(N as u32, N as u32, Some([0, 0, 0, 255]));
    let l = d.active_layer_mut().unwrap();
    for y in 0..N {
        for x in 0..N {
            let v = if (x / 4) % 2 == 0 { 255 } else { 0 };
            l.pixels.set8(x, y, [v, v, v, 255]);
        }
    }
    d
}

fn run(d: &mut Document, kind: FxKind, settings: &[(usize, f32)]) {
    let mut fx = Fx::new(kind);
    for &(i, v) in settings {
        fx.values[i] = v;
    }
    let id = d.active.unwrap();
    assert!(filter::apply_to_layer(d, id, Filter::Fx(fx)), "{kind:?}");
}

fn at(d: &Document, x: i32, y: i32) -> i32 {
    i32::from(d.active_layer().unwrap().pixels.get8(x, y)[0])
}

/// How much the stripes still differ around a point (0 = flat grey).
fn contrast(d: &Document, cx: i32, cy: i32) -> i32 {
    let values: Vec<i32> = (-6..=6).map(|dx| at(d, cx + dx, cy)).collect();
    values.iter().max().unwrap() - values.iter().min().unwrap()
}

#[test]
fn field_blur_blurs_everything_with_one_pin_and_keeps_a_zero_pin_sharp() {
    let mut one = stripes();
    run(&mut one, FxKind::FieldBlur, &[(3, 10.0)]);
    assert!(contrast(&one, 60, 60) < 150 && contrast(&one, 10, 100) < 150);

    let mut two = stripes();
    // A second pin at the left edge with no blur.
    run(
        &mut two,
        FxKind::FieldBlur,
        &[(3, 10.0), (4, 1.0), (5, 3.0), (6, 50.0), (7, 0.0)],
    );
    assert!(
        contrast(&two, 6, 60) > contrast(&two, 110, 60),
        "sharp near the zero pin"
    );
}

#[test]
fn iris_blur_is_sharp_inside_the_ellipse_and_blurred_outside() {
    let mut d = stripes();
    run(&mut d, FxKind::IrisBlur, &[(6, 30.0)]);
    assert_eq!(contrast(&d, 60, 60), 255, "the center keeps its stripes");
    assert!(contrast(&d, 8, 8) < 200, "the corner is blurred");
}

#[test]
fn tilt_shift_keeps_a_band_sharp() {
    let mut d = stripes();
    run(&mut d, FxKind::TiltShiftBlur, &[(5, 30.0)]);
    // Stripes run up and down, so a horizontal band keeps them only if the
    // band is horizontal: check the middle row against the top row.
    assert!(contrast(&d, 60, 60) > contrast(&d, 60, 5) + 60);
}

#[test]
fn spin_blur_leaves_the_centre_and_smears_the_outside() {
    let mut d = stripes();
    run(&mut d, FxKind::SpinBlur, &[(4, 40.0)]);
    assert_eq!(at(&d, 60, 60), at(&stripes(), 60, 60));
    let changed = (0..N)
        .filter(|&x| at(&d, x, 5) != at(&stripes(), x, 5))
        .count();
    assert!(changed > 30, "{changed}");
}

#[test]
fn path_blur_smears_along_the_path_only() {
    let mut d = stripes();
    run(&mut d, FxKind::PathBlur, &[(4, 24.0)]);
    // The default path is horizontal across the middle, across the stripes.
    assert!(contrast(&d, 60, 60) < 150, "blurred on the path");
    assert_eq!(contrast(&d, 60, 5), 255, "untouched far from the path");
}

#[test]
fn all_five_are_in_the_blur_menu_and_marked_basic() {
    use photogon_core::filter::fx::Group;
    for kind in [
        FxKind::FieldBlur,
        FxKind::IrisBlur,
        FxKind::TiltShiftBlur,
        FxKind::SpinBlur,
        FxKind::PathBlur,
    ] {
        let s = kind.spec();
        assert_eq!(s.group, Group::Blur);
        assert!(s.label().contains("(basic)"), "{}", s.name);
    }
}
