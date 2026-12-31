//! Magnetic Lasso and region growing on synthetic images.

#![allow(clippy::unwrap_used)]

use photogon_core::segment::{Image, Lasso, LassoSettings, RegionSettings, grow_region};

fn image(w: usize, h: usize, f: impl Fn(usize, usize) -> [f32; 3]) -> Image {
    let px = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| f(x, y))
        .collect();
    Image::new(w, h, px)
}

/// A dark disc on a light background with a gentle gradient.
fn disc() -> Image {
    image(100, 100, |x, y| {
        let d = ((x as f32 - 50.0).powi(2) + (y as f32 - 50.0).powi(2)).sqrt();
        let base = 0.85 + 0.1 * (x as f32 / 100.0);
        let v = if d < 25.0 { 0.15 } else { base };
        [v, v, v]
    })
}

fn radius_of(p: (f32, f32)) -> f32 {
    ((p.0 - 50.0).powi(2) + (p.1 - 50.0).powi(2)).sqrt()
}

#[test]
fn magnetic_lasso_follows_a_circle_not_the_chords() {
    let mut lasso = Lasso::new(&disc(), LassoSettings::default());
    // Clicks a few pixels off the edge: they must snap onto it.
    for (x, y) in [(79, 50), (50, 79), (21, 50), (50, 21)] {
        lasso.click((x, y));
    }
    let outline = lasso.close();
    assert!(
        outline.len() > 100,
        "a traced path, not four chords: {}",
        outline.len()
    );
    let off: Vec<f32> = outline
        .iter()
        .map(|&p| (radius_of(p) - 25.0).abs())
        .collect();
    let worst = off.iter().copied().fold(0.0, f32::max);
    let mean = off.iter().sum::<f32>() / off.len() as f32;
    assert!(worst < 2.5 && mean < 1.0, "mean {mean} worst {worst}");
}

#[test]
fn magnetic_lasso_fastens_points_by_itself_and_can_undo() {
    let mut lasso = Lasso::new(
        &disc(),
        LassoSettings {
            frequency: 16,
            ..LassoSettings::default()
        },
    );
    lasso.start((75, 50));
    for step in 0..=60 {
        let a = step as f32 * 0.07;
        lasso.hover((
            (50.0 + 25.0 * a.cos()) as i32,
            (50.0 + 25.0 * a.sin()) as i32,
        ));
    }
    assert!(
        lasso.anchors().len() >= 3,
        "anchors: {}",
        lasso.anchors().len()
    );
    let n = lasso.anchors().len();
    lasso.undo_anchor();
    assert_eq!(lasso.anchors().len(), n - 1);
}

fn two_regions() -> Image {
    // Red left, near-red right, parted by a thin dark line; blue strip below.
    image(100, 80, |x, y| match (x, y) {
        (50, _) if y < 60 => [0.1, 0.0, 0.0],
        (_, 60..) => [0.0, 0.0, 0.9],
        (0..50, _) => [0.9, 0.1, 0.1],
        _ => [0.88, 0.12, 0.1],
    })
}

#[test]
fn region_growing_fills_an_area_and_stops_at_edges() {
    let settings = RegionSettings {
        radius: 4.0,
        ..RegionSettings::default()
    };
    let mask = grow_region(&two_regions(), &[(10.0, 20.0), (30.0, 20.0)], settings);
    let at = |x: usize, y: usize| mask[y * 100 + x];
    assert_eq!((at(5, 5), at(45, 55)), (255, 255), "the whole red area");
    assert_eq!(
        at(70, 30),
        0,
        "not across the dark line, though the color matches"
    );
    assert_eq!(at(20, 70), 0, "not into the blue strip");
}

#[test]
fn selection_brush_stays_under_the_brush() {
    let settings = RegionSettings {
        radius: 4.0,
        brush_only: true,
        ..RegionSettings::default()
    };
    let mask = grow_region(&two_regions(), &[(20.0, 20.0)], settings);
    let at = |x: usize, y: usize| mask[y * 100 + x];
    assert_eq!(at(20, 20), 255);
    assert_eq!(at(20, 40), 0, "same color, but outside the brush");
}

use photogon_core::segment::{GrabCut, Hint, grabcut, guided_filter};

/// Outside the box is background, inside undecided.
fn box_hints(w: usize, h: usize, (x0, y0, bw, bh): (usize, usize, usize, usize)) -> Vec<Hint> {
    let inside = |x, y| (x0..x0 + bw).contains(&x) && (y0..y0 + bh).contains(&y);
    let hint = |i: usize| match inside(i % w, i / w) {
        true => Hint::Maybe,
        false => Hint::Background,
    };
    (0..w * h).map(hint).collect()
}

/// A red disc on green with a little texture, so models have to generalise.
fn red_on_green(w: usize, h: usize) -> (Image, Vec<bool>) {
    let truth: Vec<bool> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            ((x as f32 - w as f32 / 2.0).powi(2) + (y as f32 - h as f32 / 2.0).powi(2)).sqrt()
                < h as f32 * 0.28
        })
        .collect();
    let img = image(w, h, |x, y| {
        let noise = (((x * 7 + y * 13) % 11) as f32 - 5.0) * 0.01;
        if truth[y * w + x] {
            [0.8 + noise, 0.15, 0.15 + noise]
        } else {
            [0.2, 0.6 + noise, 0.25]
        }
    });
    (img, truth)
}

fn overlap(a: &[bool], b: &[bool]) -> f32 {
    let both = a.iter().zip(b).filter(|(x, y)| **x && **y).count();
    let either = a.iter().zip(b).filter(|(x, y)| **x || **y).count();
    both as f32 / either.max(1) as f32
}

#[test]
fn grabcut_cuts_a_disc_out_of_a_loose_box() {
    let (img, truth) = red_on_green(64, 64);
    let hints = box_hints(64, 64, (8, 8, 48, 48));
    let got = grabcut(&img, &hints, GrabCut::default());
    let score = overlap(&got, &truth);
    assert!(score > 0.93, "overlap with the disc was {score}");
    assert!(
        !got[0] && got[32 * 64 + 32],
        "outside the box is background"
    );
}

#[test]
fn grabcut_respects_sure_hints() {
    let (img, _) = red_on_green(32, 32);
    let mut hints = box_hints(32, 32, (2, 2, 28, 28));
    hints[16 * 32 + 3] = Hint::Object;
    hints[16 * 32 + 16] = Hint::Background;
    let got = grabcut(&img, &hints, GrabCut::default());
    assert!(got[16 * 32 + 3] && !got[16 * 32 + 16]);
}

#[test]
fn guided_filter_keeps_a_soft_mask_on_the_image_edge() {
    let (img, truth) = red_on_green(64, 64);
    // A mask pushed 3 pixels off the true edge, then blurred by the filter.
    let rough: Vec<f32> = (0..64 * 64)
        .map(|i| {
            let (x, y) = ((i % 64) as f32, (i / 64) as f32);
            if ((x - 32.0).powi(2) + (y - 32.0).powi(2)).sqrt() < 21.0 {
                1.0
            } else {
                0.0
            }
        })
        .collect();
    let out = guided_filter(&img, &rough, 6, 1e-3);
    let got: Vec<bool> = out.iter().map(|&v| v > 0.5).collect();
    assert!(
        overlap(&got, &truth)
            > overlap(&rough.iter().map(|&v| v > 0.5).collect::<Vec<_>>(), &truth)
    );
}

use photogon_core::segment::{cut_out_box, find_subject};

#[test]
fn object_selection_from_a_box_on_a_larger_image() {
    // 300 px wide, so the cut runs on a reduced copy and is enlarged again.
    let (img, truth) = red_on_green(300, 240);
    let mask = cut_out_box(&img, (40, 30, 220, 180)).unwrap();
    let got: Vec<bool> = mask.iter().map(|&v| v > 0.5).collect();
    let score = overlap(&got, &truth);
    assert!(score > 0.93, "overlap {score}");
    assert!(
        cut_out_box(&img, (0, 0, 2, 2)).is_none(),
        "tiny boxes are refused"
    );
}

#[test]
fn select_subject_finds_the_odd_one_out() {
    let (img, truth) = red_on_green(200, 160);
    let mask = find_subject(&img).unwrap();
    let got: Vec<bool> = mask.iter().map(|&v| v > 0.5).collect();
    assert!(
        overlap(&got, &truth) > 0.9,
        "overlap {}",
        overlap(&got, &truth)
    );
    let plain = image(120, 90, |x, _| [0.5 + x as f32 * 1e-4, 0.5, 0.5]);
    assert!(
        find_subject(&plain).is_none(),
        "nothing stands out of a plain field"
    );
}
