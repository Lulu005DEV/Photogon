//! Colour Halftone, Crystallize, Pointillize, Facet, Fragment and Mezzotint.

#![allow(clippy::unwrap_used)]

use std::collections::HashSet;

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

fn ramp() -> Document {
    let mut d = flat(0);
    (0..N).for_each(|y| (0..N).for_each(|x| set(&mut d, x, y, (x * 4) as u8)));
    d
}

#[test]
fn crystallize_makes_flat_cells_and_follows_the_seed() {
    let mut a = ramp();
    run(&mut a, FxKind::Crystallize, &[(0, 12.0), (1, 5.0)]);
    let colours: HashSet<[u8; 4]> = (0..N)
        .flat_map(|y| (0..N).map(move |x| (x, y)))
        .map(|(x, y)| a.active_layer().unwrap().pixels.get8(x, y))
        .collect();
    assert!(colours.len() < 70, "{} colors", colours.len());
    let same = (0..N - 1)
        .filter(|&x| level(&a, x, 30) == level(&a, x + 1, 30))
        .count();
    assert!(same > 40, "{same} of 60 neighbors match");
    let (mut b, mut c) = (ramp(), ramp());
    run(&mut b, FxKind::Crystallize, &[(0, 12.0), (1, 5.0)]);
    run(&mut c, FxKind::Crystallize, &[(0, 12.0), (1, 6.0)]);
    assert_eq!(all(&a), all(&b));
    assert_ne!(all(&a), all(&c));
}

#[test]
fn pointillize_leaves_the_chosen_ground_between_dots() {
    for (ground, want) in [(0.0, 255), (1.0, 0)] {
        let mut d = flat(128);
        run(&mut d, FxKind::Pointillize, &[(0, 14.0), (1, ground)]);
        let values = all(&d);
        let gaps = values.iter().filter(|&&v| v == want).count();
        let dots = values.iter().filter(|&&v| (120..=136).contains(&v)).count();
        assert!(gaps > 100, "ground {ground}: {gaps} gap pixels");
        assert!(dots > 500, "ground {ground}: {dots} dot pixels");
    }
}

#[test]
fn fragment_lays_four_quarter_strength_copies_around_the_original() {
    let mut d = flat(0);
    (29..=31).for_each(|y| (29..=31).for_each(|x| set(&mut d, x, y, 255)));
    run(&mut d, FxKind::Fragment, &[(0, 8.0)]);
    for (x, y) in [(22, 22), (38, 22), (22, 38), (38, 38)] {
        let v = level(&d, x, y);
        assert!((60..=68).contains(&v), "copy at {x},{y} is {v}");
    }
    assert_eq!(level(&d, 30, 30), 0);
}

#[test]
fn mezzotint_is_only_black_or_white_and_tracks_the_tone() {
    let mut d = flat(128);
    run(&mut d, FxKind::Mezzotint, &[(0, 0.0), (1, 3.0)]);
    let values = all(&d);
    assert!(values.iter().all(|&v| v == 0 || v == 255));
    let lit = values.iter().filter(|&&v| v == 255).count() as f32 / values.len() as f32;
    assert!((0.4..=0.6).contains(&lit), "{lit} lit");
    let mut again = flat(128);
    run(&mut again, FxKind::Mezzotint, &[(0, 0.0), (1, 3.0)]);
    assert_eq!(values, all(&again));
}

#[test]
fn facet_keeps_a_hard_edge_where_a_blur_would_not() {
    let mut d = flat(0);
    (0..N).for_each(|y| (30..N).for_each(|x| set(&mut d, x, y, 255)));
    run(&mut d, FxKind::Facet, &[(0, 3.0)]);
    assert!((0..N).all(|x| matches!(level(&d, x, 30), 0 | 255)));
    assert_eq!(level(&d, 5, 30), 0);
    assert_eq!(level(&d, 55, 30), 255);
}

#[test]
fn colour_halftone_prints_nothing_on_white_and_dots_on_grey() {
    let mut white = flat(255);
    run(&mut white, FxKind::ColourHalftone, &[(0, 8.0)]);
    assert!(all(&white).iter().all(|&v| v >= 250));
    let mut grey = flat(128);
    run(&mut grey, FxKind::ColourHalftone, &[(0, 8.0)]);
    let values = all(&grey);
    assert!(values.iter().any(|&v| v < 60), "no dark dot pixels");
    assert!(values.iter().any(|&v| v > 200), "no paper showing");
    let mut black = flat(0);
    run(&mut black, FxKind::ColourHalftone, &[(0, 8.0)]);
    let mean = all(&black).iter().sum::<i32>() / (N * N);
    assert!(mean < 30, "black prints with mean {mean}");
}

#[test]
fn colour_halftone_screen_style_is_black_where_the_picture_is_black() {
    let mut d = flat(0);
    run(&mut d, FxKind::ColourHalftone, &[(0, 8.0), (1, 1.0)]);
    assert!(all(&d).iter().all(|&v| v <= 5));
    let mut light = flat(255);
    run(&mut light, FxKind::ColourHalftone, &[(0, 8.0), (1, 1.0)]);
    let mean = all(&light).iter().sum::<i32>() / (N * N);
    assert!(mean > 200, "white screens to mean {mean}");
}
