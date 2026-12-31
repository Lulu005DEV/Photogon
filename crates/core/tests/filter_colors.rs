//! Filters keep to the colors of the picture: no black from clear pixels, no
//! darker or lighter picture than before, no colors in between that nobody
//! asked for.

#![allow(clippy::unwrap_used)]

use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::filter::{Filter, apply_to_layer};
use photogon_core::{Document, IRect};

const SIDE: i32 = 160;

fn run(kind: FxKind, set: &[(usize, f32)], color: impl Fn(i32, i32) -> [f32; 4]) -> Vec<[f32; 4]> {
    let mut doc = Document::new(SIDE as u32, SIDE as u32, None);
    let id = doc.active.unwrap();
    let all = IRect::new(0, 0, SIDE, SIDE);
    let px: Vec<[f32; 4]> = (0..SIDE * SIDE)
        .map(|i| color(i % SIDE, i / SIDE))
        .collect();
    doc.layer_mut(id).unwrap().write_canvas(all, &px);
    let mut fx = Fx::new(kind);
    set.iter().for_each(|(i, v)| fx.values[*i] = *v);
    assert!(apply_to_layer(&mut doc, id, Filter::Fx(fx)));
    doc.layer(id).unwrap().read_canvas(all)
}

/// A light disc, soft at its edge, on nothing.
fn disc(x: i32, y: i32) -> [f32; 4] {
    let far = (x as f32 - 80.0).hypot(y as f32 - 80.0);
    let a = ((56.0 - far) / 6.0).clamp(0.0, 1.0);
    let light = 0.7 + (x as f32 / 9.0).sin() * 0.1;
    if a > 0.0 {
        [light, light, light - 0.1, a]
    } else {
        [0.0; 4]
    }
}

#[test]
fn a_halftone_is_as_light_as_the_picture() {
    for level in [0.1, 0.35, 0.6, 0.85] {
        for style in [0.0, 1.0] {
            let gray = |_, _| [level, level, level, 1.0];
            let out = run(FxKind::ColourHalftone, &[(1, style)], gray);
            let mean = out.iter().map(|p| p[0] + p[1] + p[2]).sum::<f32>() / out.len() as f32 / 3.0;
            assert!((mean - level).abs() < 0.05, "{level} becomes {mean}");
        }
    }
}

#[test]
fn hdr_toning_does_not_count_clear_pixels() {
    let mean = |px: &[[f32; 4]]| {
        let all: f32 = px.iter().map(|p| p[3]).sum();
        px.iter().map(|p| p[1] * p[3]).sum::<f32>() / all
    };
    let before: Vec<[f32; 4]> = (0..SIDE * SIDE).map(|i| disc(i % SIDE, i / SIDE)).collect();
    let after = run(FxKind::HdrToning, &[], disc);
    let (a, b) = (mean(&before), mean(&after));
    assert!((a - b).abs() < 0.12, "{a} becomes {b}");
}

#[test]
fn what_is_moved_at_a_clear_edge_is_not_black() {
    for kind in [
        FxKind::Glass,
        FxKind::Spatter,
        FxKind::SprayedStrokes,
        FxKind::OceanRipple,
    ] {
        let out = run(kind, &[], disc);
        let black = out.iter().filter(|p| p[3] > 0.05 && p[0] < 0.4).count();
        assert_eq!(black, 0, "{kind:?}");
    }
}

#[test]
fn cutout_has_no_rings_between_light_and_dark() {
    // A white square on black passes no gray on its way.
    let square = |x: i32, y: i32| {
        let on = (50..110).contains(&x) && (50..110).contains(&y);
        let v = if on { 1.0 } else { 0.0 };
        [v, v, v, 1.0]
    };
    let out = run(FxKind::Cutout, &[(0, 8.0)], square);
    for y in 60..100 {
        let row = &out[(y * SIDE) as usize..][..SIDE as usize];
        let gray = row.iter().filter(|p| (0.1..0.9).contains(&p[0])).count();
        assert!(gray <= 6, "{gray} gray pixels in row {y}");
    }
}

#[test]
fn a_mirrored_picture_is_sharpened_the_same() {
    // Two soft-edged things with a gap whose middle is as far from both.
    let gap = |x: i32, y: i32| {
        let far = ((x - 80).abs() - 5).min(60 - (y - 80).abs());
        let a = (far as f32 / 4.0).clamp(0.0, 1.0);
        let v = if x < 80 { 0.8 } else { 0.3 };
        if a > 0.0 { [v, v, v, a] } else { [0.0; 4] }
    };
    for kind in [FxKind::SharpenMore, FxKind::SharpenEdges] {
        let plain = run(kind, &[], gap);
        let mirrored = run(kind, &[], |x, y| gap(SIDE - 1 - x, y));
        for i in 0..SIDE * SIDE {
            let j = (i / SIDE) * SIDE + SIDE - 1 - i % SIDE;
            let (a, b) = (plain[i as usize], mirrored[j as usize]);
            assert!(
                (0..4).all(|k| (a[k] - b[k]).abs() < 0.01),
                "{kind:?} {a:?} {b:?}"
            );
        }
    }
}
