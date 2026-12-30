//! Shadows/Highlights, Clarity, Grain, HDR Toning and Dehaze.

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
    assert!(filter::apply_to_layer(d, id, Filter::Fx(fx)), "{kind:?}");
}

fn every(d: &Document) -> Vec<i32> {
    (0..N)
        .flat_map(|y| (0..N).map(move |x| (x, y)))
        .map(|(x, y)| level(d, x, y))
        .collect()
}

#[test]
fn shadows_lift_dark_areas_and_highlights_pull_bright_ones_down() {
    let mut dark = flat(30);
    run(&mut dark, FxKind::ShadowsHighlights, &[(0, 60.0), (1, 0.0)]);
    assert!(level(&dark, 30, 30) > 60, "{}", level(&dark, 30, 30));
    let mut bright = flat(230);
    run(
        &mut bright,
        FxKind::ShadowsHighlights,
        &[(0, 0.0), (1, 60.0)],
    );
    assert!(level(&bright, 30, 30) < 190);
    let mut same = flat(120);
    run(&mut same, FxKind::ShadowsHighlights, &[(0, 0.0), (1, 0.0)]);
    assert!(every(&same).iter().all(|&v| v == 120));
}

#[test]
fn clarity_sharpens_local_contrast_one_way_or_the_other() {
    let patch = || {
        let mut d = flat(128);
        (29..=31).for_each(|y| (29..=31).for_each(|x| set(&mut d, x, y, 160)));
        d
    };
    let (mut more, mut less) = (patch(), patch());
    run(&mut more, FxKind::Clarity, &[(0, 80.0), (1, 10.0)]);
    run(&mut less, FxKind::Clarity, &[(0, -80.0), (1, 10.0)]);
    assert!(level(&more, 30, 30) > 165, "{}", level(&more, 30, 30));
    assert!(level(&less, 30, 30) < 155, "{}", level(&less, 30, 30));
}

#[test]
fn grain_follows_the_seed_and_keeps_pure_black_black() {
    let (mut a, mut b, mut c) = (flat(128), flat(128), flat(128));
    run(&mut a, FxKind::Grain, &[(0, 60.0), (3, 2.0)]);
    run(&mut b, FxKind::Grain, &[(0, 60.0), (3, 2.0)]);
    run(&mut c, FxKind::Grain, &[(0, 60.0), (3, 3.0)]);
    assert_eq!(every(&a), every(&b));
    assert_ne!(every(&a), every(&c));
    assert!(every(&a).iter().any(|&v| v != 128));
    let mut black = flat(0);
    run(&mut black, FxKind::Grain, &[(0, 100.0)]);
    assert!(every(&black).iter().all(|&v| v == 0));
}

#[test]
fn hdr_toning_squeezes_the_gap_between_a_dark_and_a_bright_area() {
    let mut d = flat(40);
    (0..N).for_each(|y| (30..N).for_each(|x| set(&mut d, x, y, 220)));
    let before = level(&d, 50, 30) - level(&d, 10, 30);
    run(
        &mut d,
        FxKind::HdrToning,
        &[(2, 4.0), (3, 100.0), (4, 100.0)],
    );
    let after = level(&d, 50, 30) - level(&d, 10, 30);
    assert!(after < before - 20, "{before} -> {after}");
}

#[test]
fn dehaze_restores_contrast_lost_to_haze_and_negative_amounts_add_it() {
    let stripes = || {
        let mut d = flat(0);
        for y in 0..N {
            for x in 0..N {
                let scene = if (x / 4) % 2 == 0 { 60.0 } else { 200.0 };
                set(&mut d, x, y, (scene * 0.6 + 220.0 * 0.4) as u8);
            }
        }
        d
    };
    let hazy = stripes();
    let gap = |d: &Document| level(d, 6, 30) - level(d, 2, 30);
    let mut clear = stripes();
    run(&mut clear, FxKind::Dehaze, &[(0, 80.0), (1, 6.0)]);
    assert!(
        gap(&clear) > gap(&hazy) + 15,
        "{} -> {}",
        gap(&hazy),
        gap(&clear)
    );
    let mut worse = stripes();
    run(&mut worse, FxKind::Dehaze, &[(0, -80.0)]);
    assert!(gap(&worse) < gap(&hazy));
}
