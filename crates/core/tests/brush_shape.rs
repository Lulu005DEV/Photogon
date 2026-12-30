//! The brush engine: tip shape, spacing, smoothing, symmetry and the pencil.

mod support_brush;

use photogon_core::paint::{BrushImages, BrushSettings, Mask, Symmetry, TipKind};
use std::sync::Arc;
use support_brush::*;

#[test]
fn a_turned_flat_tip_paints_a_slanted_bar() {
    let (mut doc, id) = page();
    let tip = BrushSettings {
        roundness: 0.2,
        angle: 90.0,
        ..brush(40.0)
    };
    draw(&mut doc, id, tip, &[(60.0, 40.0)]);
    let (x0, y0, x1, y1) = extent(&doc);
    // Turned a quarter turn, the long side runs up and down.
    assert!(y1 - y0 > 30, "tall: {y0}..{y1}");
    assert!(x1 - x0 < 14, "narrow: {x0}..{x1}");
}

#[test]
fn a_sampled_tip_stamps_its_picture() {
    let (mut doc, id) = page();
    // A plus sign.
    let mut data = vec![0u8; 9 * 9];
    for i in 0..9 {
        data[4 * 9 + i] = 255;
        data[i * 9 + 4] = 255;
    }
    let images = BrushImages {
        tip: Some(Arc::new(Mask::new(9, 9, data).unwrap())),
        ..BrushImages::default()
    };
    let tip = BrushSettings {
        tip: TipKind::Sampled,
        ..brush(45.0)
    };
    let mut kit_images = kit(images);
    kit_images.pressure = 1.0;
    draw_with(
        &mut doc,
        id,
        tip,
        kit_images,
        photogon_core::paint::StrokeMode::Paint([0, 0, 0, 255]),
        &[(60.0, 40.0)],
    );
    assert!(darkness(&doc, 60, 40) > 200, "center of the plus");
    assert!(darkness(&doc, 60, 20) > 200, "arm of the plus");
    assert_eq!(darkness(&doc, 45, 25), 0, "the gap between the arms");
}

#[test]
fn spacing_sets_how_far_apart_dabs_land() {
    let (mut doc, id) = page();
    let spaced = BrushSettings {
        spacing: 3.0,
        ..brush(6.0)
    };
    draw(&mut doc, id, spaced, &[(10.0, 40.0), (100.0, 40.0)]);
    // 18 pixels between dabs of a 6 pixel brush leaves gaps.
    assert!(darkness(&doc, 10, 40) > 200);
    assert_eq!(darkness(&doc, 19, 40), 0);
    assert!(darkness(&doc, 28, 40) > 200);
}

#[test]
fn smoothing_evens_out_a_wobbly_line() {
    let wobble: Vec<(f32, f32)> = (0..40)
        .map(|i| {
            (
                10.0 + i as f32 * 2.5,
                40.0 + if i % 2 == 0 { 8.0 } else { -8.0 },
            )
        })
        .collect();
    let spread = |smoothing: f32| {
        let (mut doc, id) = page();
        let b = BrushSettings {
            smoothing,
            ..brush(4.0)
        };
        draw(&mut doc, id, b, &wobble);
        // The middle of the line, away from where it starts and stops.
        let (top, bottom) = band(&doc, 45, 75);
        bottom - top
    };
    let (raw, smooth) = (spread(0.0), spread(0.85));
    assert!(raw > 15, "unsmoothed zigzag spans {raw}");
    assert!(smooth < raw - 6, "smoothed {smooth} against {raw}");
}

#[test]
fn symmetry_mirrors_every_dab() {
    let (mut doc, id) = page();
    let b = BrushSettings {
        symmetry: Symmetry::Both,
        ..brush(8.0)
    };
    draw(&mut doc, id, b, &[(20.0, 15.0), (40.0, 25.0)]);
    for &(x, y) in &[(20, 15), (40, 25)] {
        assert!(darkness(&doc, x, y) > 200);
        assert!(darkness(&doc, W - x, y) > 200, "mirrored across");
        assert!(darkness(&doc, x, H - y) > 200, "mirrored down");
        assert!(darkness(&doc, W - x, H - y) > 200, "both");
    }
}

#[test]
fn radial_symmetry_makes_the_requested_copies() {
    let (mut doc, id) = page();
    let b = BrushSettings {
        symmetry: Symmetry::Radial(3),
        symmetry_centre: Some((60.0, 40.0)),
        ..brush(6.0)
    };
    draw(&mut doc, id, b, &[(60.0, 20.0)]);
    let dark = dark_pixels(&doc, 100);
    let single = {
        let (mut d, i) = page();
        draw(&mut d, i, brush(6.0), &[(60.0, 20.0)]);
        dark_pixels(&d, 100)
    };
    // Each copy lands on a different sub-pixel position, so edges differ a little.
    assert!(
        dark.abs_diff(single * 3) <= single / 8,
        "{dark} against {}",
        single * 3
    );
}

#[test]
fn the_pencil_has_no_soft_edges() {
    let (mut doc, id) = page();
    draw(
        &mut doc,
        id,
        BrushSettings {
            size: 5.0,
            ..BrushSettings::pencil()
        },
        &[(20.3, 20.7), (70.8, 33.2)],
    );
    let flat = photogon_core::composite::flatten(&doc);
    assert!(
        flat.iter().all(|p| p[0] == 0 || p[0] == 255),
        "only black and white"
    );
    let dark = flat.iter().filter(|p| p[0] == 0).count();
    assert!(dark > 200);
}

#[test]
fn a_one_pixel_pencil_paints_exactly_one_pixel() {
    let (mut doc, id) = page();
    draw(&mut doc, id, BrushSettings::pencil(), &[(30.4, 30.6)]);
    assert_eq!(dark_pixels(&doc, 0), 1);
    assert_eq!(darkness(&doc, 30, 30), 255);
}
