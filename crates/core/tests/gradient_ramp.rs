//! Gradients with several stops, transparency, dither and blend modes.

#![allow(clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::color::WHITE;
use photogon_core::composite::render_display;
use photogon_core::fill::{ColorRamp, Stop};
use photogon_core::paint::gradient::{Gradient, GradientShape, apply};
use photogon_core::{Document, IRect};

fn white(w: u32, h: u32) -> Document {
    Document::new(w, h, Some(WHITE))
}

fn row(doc: &Document, y: i32) -> Vec<[u8; 4]> {
    render_display(doc, IRect::new(0, y, doc.width as i32, 1))
}

fn stops(list: &[(f32, [u8; 4])]) -> ColorRamp {
    let stops = list.iter().map(|&(pos, color)| Stop::new(pos, color));
    ColorRamp::of(stops.collect())
}

fn across(doc: &mut Document, g: &Gradient) {
    let id = doc.active.unwrap();
    let w = doc.width as f32;
    assert!(apply(doc, id, g, (0.0, 0.0), (w, 0.0)));
}

#[test]
fn three_stops_pass_through_the_middle_colour() {
    let mut doc = white(200, 4);
    let mut g = Gradient::two(GradientShape::Linear, [0; 4], [0; 4], 1.0);
    g.dither = false;
    g.ramp = stops(&[
        (0.0, [255, 0, 0, 255]),
        (0.5, [0, 255, 0, 255]),
        (1.0, [0, 0, 255, 255]),
    ]);
    across(&mut doc, &g);
    let r = row(&doc, 1);
    assert!(r[0][0] > 250 && r[0][1] < 6, "starts red: {:?}", r[0]);
    assert!(
        r[100][1] > 245 && r[100][0] < 10 && r[100][2] < 10,
        "green in the middle: {:?}",
        r[100]
    );
    assert!(r[199][2] > 250 && r[199][0] < 6, "ends blue: {:?}", r[199]);
    let quarter = r[50];
    assert!(
        (i32::from(quarter[0]) - i32::from(quarter[1])).abs() < 8,
        "halfway red to green: {quarter:?}"
    );
}

#[test]
fn a_transparent_stop_fades_to_the_picture_below() {
    let mut doc = white(100, 4);
    let mut g = Gradient::two(GradientShape::Linear, [0, 0, 0, 255], [0, 0, 0, 0], 1.0);
    g.dither = false;
    across(&mut doc, &g);
    let r = row(&doc, 0);
    assert!(r[0][0] < 5, "solid at the start");
    assert!(r[99][0] > 250, "gone at the end");
    assert!(
        (i32::from(r[50][0]) - 128).abs() < 8,
        "half way: {:?}",
        r[50]
    );
}

#[test]
fn dither_breaks_up_bands_and_can_be_turned_off() {
    let ramp_of = |dither: bool| {
        let mut doc = white(1000, 4);
        let mut g = Gradient::two(
            GradientShape::Linear,
            [0, 0, 0, 255],
            [40, 40, 40, 255],
            1.0,
        );
        g.dither = dither;
        across(&mut doc, &g);
        row(&doc, 1)
    };
    let (plain, noisy) = (ramp_of(false), ramp_of(true));
    assert!(
        plain.windows(2).all(|w| w[0][0] <= w[1][0]),
        "no dither: never steps back"
    );
    assert!(
        noisy.windows(2).any(|w| w[0][0] > w[1][0]),
        "dither: pixels jitter by one level"
    );
    let worst = plain
        .iter()
        .zip(&noisy)
        .map(|(a, b)| a[0].abs_diff(b[0]))
        .max()
        .unwrap();
    assert!(worst <= 1, "only by one level, not more: {worst}");
}

#[test]
fn a_blend_mode_mixes_with_what_is_underneath() {
    let mut doc = Document::new(100, 4, Some([128, 128, 128, 255]));
    let mut g = Gradient::two(
        GradientShape::Linear,
        [255, 0, 0, 255],
        [255, 0, 0, 255],
        1.0,
    );
    g.blend = BlendMode::Multiply;
    g.dither = false;
    across(&mut doc, &g);
    let p = row(&doc, 0)[50];
    assert!(p[0] > 120 && p[0] < 136, "red keeps its strength: {p:?}");
    assert!(
        p[1] < 3 && p[2] < 3,
        "multiply with red removes green and blue: {p:?}"
    );
}

#[test]
fn opacity_scales_the_gradient() {
    let mut doc = white(100, 4);
    let mut g = Gradient::two(GradientShape::Linear, [0, 0, 0, 255], [0, 0, 0, 255], 0.5);
    g.dither = false;
    across(&mut doc, &g);
    let p = row(&doc, 0)[10];
    assert!(
        (i32::from(p[0]) - 128).abs() < 3,
        "half strength black on white: {p:?}"
    );
}
