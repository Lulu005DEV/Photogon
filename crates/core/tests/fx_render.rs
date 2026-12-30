//! Clouds, Difference Clouds, Fibres, Lens Flare, Lighting Effects, Picture
//! Frame, Flame and Tree.

#![allow(clippy::unwrap_used)]

use photogon_core::Document;
use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::filter::{self, Filter};

const N: i32 = 61;

fn flat(v: u8) -> Document {
    Document::new(N as u32, N as u32, Some([v, v, v, 255]))
}

/// A picture with nothing on its layer.
fn empty() -> Document {
    let mut d = flat(0);
    let layer = d.active_layer_mut().unwrap();
    (0..N).for_each(|y| (0..N).for_each(|x| layer.pixels.set8(x, y, [0; 4])));
    d
}

fn px(d: &Document, x: i32, y: i32) -> [u8; 4] {
    d.active_layer().unwrap().pixels.get8(x, y)
}

fn run(d: &mut Document, kind: FxKind, settings: &[(usize, f32)]) {
    let mut fx = Fx::new(kind);
    for &(i, v) in settings {
        fx.values[i] = v;
    }
    let id = d.active.unwrap();
    assert!(filter::apply_to_layer(d, id, Filter::Fx(fx)), "{kind:?}");
}

fn every(d: &Document) -> Vec<[u8; 4]> {
    (0..N)
        .flat_map(|y| (0..N).map(move |x| (x, y)))
        .map(|(x, y)| px(d, x, y))
        .collect()
}

/// Red to blue, so that a pixel's green is always zero.
const RED_BLUE: [(usize, f32); 6] = [(0, 1.0), (1, 0.0), (2, 0.0), (3, 0.0), (4, 0.0), (5, 1.0)];

#[test]
fn clouds_fill_an_empty_layer_in_the_two_colours_and_follow_the_seed() {
    let mut a = empty();
    let mut settings = RED_BLUE.to_vec();
    settings.extend([(6, 30.0), (8, 4.0)]);
    run(&mut a, FxKind::Clouds, &settings);
    for p in every(&a) {
        assert_eq!(p[3], 255);
        assert_eq!(p[1], 0);
        assert!(
            (i32::from(p[0]) + i32::from(p[2]) - 255).abs() <= 2,
            "{p:?}"
        );
    }
    let (mut b, mut c) = (empty(), empty());
    run(&mut b, FxKind::Clouds, &settings);
    settings[7] = (8, 5.0);
    run(&mut c, FxKind::Clouds, &settings);
    assert_eq!(every(&a), every(&b));
    assert_ne!(every(&a), every(&c));
}

#[test]
fn difference_clouds_invert_what_a_white_picture_gets_from_plain_clouds() {
    let (mut plain, mut diff) = (flat(255), flat(255));
    run(&mut plain, FxKind::Clouds, &[(6, 30.0)]);
    run(&mut diff, FxKind::DifferenceClouds, &[(6, 30.0)]);
    for (a, b) in every(&plain).iter().zip(every(&diff)) {
        assert!((255 - i32::from(a[0]) - i32::from(b[0])).abs() <= 2);
    }
}

#[test]
fn fibres_run_up_and_down() {
    let mut d = empty();
    run(&mut d, FxKind::Fibres, &[]);
    let at = |x, y| i32::from(px(&d, x, y)[0]);
    let (mut up, mut across) = (0, 0);
    for y in 0..N - 1 {
        for x in 0..N - 1 {
            up += (at(x, y + 1) - at(x, y)).abs();
            across += (at(x + 1, y) - at(x, y)).abs();
        }
    }
    assert!(up * 2 < across, "up {up}, across {across}");
}

#[test]
fn lens_flare_only_adds_light_and_is_brightest_at_the_light() {
    let mut d = flat(20);
    run(&mut d, FxKind::LensFlare, &[(1, 30.0), (2, 25.0)]);
    assert!(every(&d).iter().all(|p| p[0] >= 20));
    assert!(px(&d, 18, 15)[0] > 200);
    assert!(px(&d, 18, 15)[0] > px(&d, 58, 58)[0]);
}

#[test]
fn lighting_effects_leave_the_dark_outside_a_narrow_spot() {
    let mut d = flat(200);
    let spot = [
        (5, 10.0),
        (11, 0.0),
        (6, 50.0),
        (7, 20.0),
        (8, 100.0),
        (9, 50.0),
        (10, 50.0),
    ];
    run(&mut d, FxKind::LightingEffects, &spot);
    assert!(px(&d, 30, 30)[0] > 100);
    assert_eq!(px(&d, 2, 58)[0], 0);
}

#[test]
fn picture_frame_draws_mitred_sides_and_leaves_the_middle_empty() {
    let mut d = empty();
    run(&mut d, FxKind::PictureFrame, &[(0, 10.0)]);
    assert_eq!(px(&d, 0, 0)[3], 255);
    assert_eq!(px(&d, 30, 9)[3], 255);
    assert_eq!(px(&d, 9, 30)[3], 255);
    assert_eq!(px(&d, 30, 10)[3], 0);
    assert_eq!(px(&d, 30, 30)[3], 0);
    let wood = px(&d, 30, 5);
    assert!(wood[0] > wood[1] && wood[1] > wood[2], "{wood:?}");
}

#[test]
fn flame_stands_on_its_base_line_and_does_not_reach_the_top() {
    let mut d = empty();
    run(
        &mut d,
        FxKind::Flame,
        &[(0, 4.0), (1, 40.0), (2, 14.0), (4, 90.0)],
    );
    let lit = every(&d).iter().filter(|p| p[3] > 0).count();
    assert!(lit > 100, "{lit} lit pixels");
    assert!((0..N).all(|x| px(&d, x, 5)[3] == 0));
    assert!((0..N).any(|x| px(&d, x, 50)[3] > 0));
}

#[test]
fn tree_has_a_brown_trunk_and_green_leaves() {
    let mut d = empty();
    run(&mut d, FxKind::Tree, &[(5, 6.0)]);
    let trunk = px(&d, 30, 56);
    assert_eq!(trunk[3], 255, "{trunk:?}");
    assert!(trunk[0] > trunk[2]);
    assert!(
        every(&d)
            .iter()
            .any(|p| p[3] == 255 && p[1] > p[0] && p[1] > p[2])
    );
    assert_eq!(px(&d, 0, 0)[3], 0);
    let mut again = empty();
    run(&mut again, FxKind::Tree, &[(5, 6.0)]);
    assert_eq!(every(&d), every(&again));
}
