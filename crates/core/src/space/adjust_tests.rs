use super::*;

#[test]
fn curves_reach_the_black_ink_on_its_own() {
    let line = || vec![(0, 0), (255, 255)];
    let up = vec![(0, 0), (128, 200), (255, 255)];
    let a = Adjustment::Curves([line(), line(), line(), line(), up]);
    let f = cmyk(&a, &Own::default());
    let out = f([0.2, 0.4, 0.6, 1.0, 0.5]);
    assert!((out[0] - 0.2).abs() < 1e-3 && out[4] > 0.75, "{out:?}");
}

#[test]
fn a_hue_shift_leaves_the_black_ink_alone() {
    let a = Adjustment::HueSaturation {
        hue: 120,
        saturation: 0,
        lightness: 0,
        colorize: false,
        ranges: None,
        limits: None,
    };
    let out = cmyk(&a, &Own::default())([1.0, 1.0, 1.0, 1.0, 0.1]);
    assert_eq!(out, [1.0, 1.0, 1.0, 1.0, 0.1]);
    let turned = cmyk(&a, &Own::default())([0.0, 1.0, 1.0, 1.0, 0.7]);
    assert!(turned[0] > 0.9 && turned[4] == 0.7, "{turned:?}");
}

#[test]
fn selective_color_takes_ink_out_of_the_blacks() {
    let mut shifts = [[0; 4]; 9];
    shifts[8] = [0, 0, 0, -50];
    let f = selective(true, shifts);
    let out = f([0.5, 0.5, 0.5, 1.0, 0.0]);
    assert!((out[4] - 0.5).abs() < 0.02, "{out:?}");
    assert!((out[0] - 0.5).abs() < 1e-3);
}

#[test]
fn lab_curves_change_a_without_the_light() {
    let line = || vec![(0, 0), (255, 255)];
    let flat = vec![(0, 128), (255, 128)];
    let a = Adjustment::Curves([line(), line(), flat, line(), line()]);
    let out = super::super::adjust_lab::lab(&a, &Own::default())([0.4, 0.9, 0.3, 1.0]);
    assert!((out[0] - 0.4).abs() < 1e-3 && (out[1] - super::super::lab::NEUTRAL).abs() < 1e-2);
}
