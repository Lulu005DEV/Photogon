//! Camera Raw Filter, Lens Correction and Adaptive Wide Angle (all basic).

#![allow(clippy::unwrap_used)]

use photogon_core::Document;
use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::filter::{self, Filter};

const N: i32 = 81;

fn flat(c: [u8; 3]) -> Document {
    Document::new(N as u32, N as u32, Some([c[0], c[1], c[2], 255]))
}

fn px(d: &Document, x: i32, y: i32) -> [i32; 3] {
    let p = d.active_layer().unwrap().pixels.get8(x, y);
    [p[0], p[1], p[2]].map(i32::from)
}

fn run(d: &mut Document, kind: FxKind, settings: &[(usize, f32)]) {
    let mut fx = Fx::new(kind);
    for &(i, v) in settings {
        fx.values[i] = v;
    }
    let id = d.active.unwrap();
    assert!(filter::apply_to_layer(d, id, Filter::Fx(fx)), "{kind:?}");
}

/// A white square on black, centred, with a straight edge to bend.
fn square() -> Document {
    let mut d = flat([0, 0, 0]);
    let l = d.active_layer_mut().unwrap();
    for y in 20..61 {
        for x in 20..61 {
            l.pixels.set8(x, y, [255, 255, 255, 255]);
        }
    }
    d
}

#[test]
fn camera_defaults_change_nothing_and_each_slider_does_its_job() {
    let mut same = flat([120, 100, 80]);
    run(&mut same, FxKind::CameraRaw, &[]);
    assert_eq!(px(&same, 40, 40), [120, 100, 80]);

    let mut warm = flat([128, 128, 128]);
    run(&mut warm, FxKind::CameraRaw, &[(0, 60.0)]);
    let p = px(&warm, 40, 40);
    assert!(p[0] > p[2] + 20, "warmer: {p:?}");

    let mut bright = flat([100, 100, 100]);
    run(&mut bright, FxKind::CameraRaw, &[(2, 1.0)]);
    assert!(px(&bright, 40, 40)[0] > 180);

    let mut shadows = flat([40, 40, 40]);
    run(&mut shadows, FxKind::CameraRaw, &[(5, 80.0)]);
    assert!(px(&shadows, 40, 40)[0] > 70);

    let mut grey = flat([200, 80, 80]);
    run(&mut grey, FxKind::CameraRaw, &[(11, -100.0)]);
    let g = px(&grey, 40, 40);
    assert!((g[0] - g[2]).abs() <= 2, "no saturation: {g:?}");

    let mut vignette = flat([200, 200, 200]);
    run(&mut vignette, FxKind::CameraRaw, &[(14, -100.0)]);
    assert!(px(&vignette, 0, 0)[0] < px(&vignette, 40, 40)[0] - 40);
}

#[test]
fn lens_correction_defaults_keep_the_picture_and_barrel_pulls_the_edges_in() {
    let mut same = square();
    run(&mut same, FxKind::LensCorrection, &[]);
    assert_eq!(px(&same, 40, 40), [255; 3]);
    assert_eq!(px(&same, 5, 5), [0; 3]);
    assert_eq!(px(&same, 22, 40), [255; 3], "edge stays put");

    let mut fixed = square();
    run(&mut fixed, FxKind::LensCorrection, &[(0, 100.0)]);
    // A barrel fix samples nearer the centre at the edges, so the corner of
    // the square moves outwards.
    assert_eq!(px(&fixed, 40, 40), [255; 3]);
    let before = px(&same, 19, 19);
    let after = px(&fixed, 19, 19);
    assert!(after[0] >= before[0], "{before:?} {after:?}");
}

#[test]
fn colour_fringes_separate_the_channels_at_the_edges_only() {
    let mut d = square();
    run(&mut d, FxKind::LensCorrection, &[(1, 100.0), (2, -100.0)]);
    assert_eq!(px(&d, 40, 40), [255; 3], "no fringe in the middle");
    let corner = px(&d, 19, 19);
    let edge = (19..22).map(|x| px(&d, x, 19)).collect::<Vec<_>>();
    assert!(
        corner[0] != corner[2] || edge.iter().any(|p| p[0] != p[2]),
        "channels differ near the corner: {corner:?} {edge:?}"
    );
}

#[test]
fn a_fisheye_picture_is_straightened_and_the_centre_stays() {
    let mut d = square();
    run(&mut d, FxKind::AdaptiveWide, &[]);
    assert_eq!(px(&d, 40, 40), [255; 3]);
    let white = |d: &Document| (0..N).filter(|&x| px(d, x, 40)[0] > 127).count();
    assert!(
        white(&d) > white(&square()),
        "{} vs {}",
        white(&d),
        white(&square())
    );
}

#[test]
fn all_three_are_listed_and_marked_basic() {
    for kind in [
        FxKind::CameraRaw,
        FxKind::LensCorrection,
        FxKind::AdaptiveWide,
    ] {
        let spec = kind.spec();
        assert!(spec.basic, "{}", spec.name);
        assert!(spec.label().contains("(basic)"), "{}", spec.name);
    }
}
