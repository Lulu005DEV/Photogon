//! Color Range, Focus Area and Select Sky on synthetic images.

#![allow(clippy::unwrap_used)]

use photogon_core::segment::{Image, Range, colour_range, find_sky, focus_area};

fn image(w: usize, h: usize, f: impl Fn(usize, usize) -> [f32; 3]) -> Image {
    let px = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| f(x, y))
        .collect();
    Image::new(w, h, px)
}

fn share(mask: &[u8], inside: impl Fn(usize) -> bool, on: impl Fn(u8) -> bool) -> f32 {
    let cells: Vec<u8> = mask
        .iter()
        .enumerate()
        .filter(|(i, _)| inside(*i))
        .map(|(_, &v)| v)
        .collect();
    cells.iter().filter(|&&v| on(v)).count() as f32 / cells.len().max(1) as f32
}

fn stripes() -> Image {
    // Red, orange, green, blue bands left to right, 20 px each.
    image(80, 20, |x, _| match x / 20 {
        0 => [0.9, 0.1, 0.1],
        1 => [0.9, 0.5, 0.1],
        2 => [0.1, 0.8, 0.2],
        _ => [0.1, 0.2, 0.9],
    })
}

#[test]
fn colour_range_sampled_fuzziness_widens_the_match() {
    let img = stripes();
    let red = Range::Sampled(vec![[0.9, 0.1, 0.1]]);
    let tight = colour_range(&img, &red, 0.1);
    let loose = colour_range(&img, &red, 0.9);
    let band = |i: usize| i % 80 / 20;
    assert!(share(&tight, |i| band(i) == 0, |v| v == 255) > 0.99);
    assert!(
        share(&tight, |i| band(i) == 1, |v| v > 0) < 0.01,
        "orange is out when tight"
    );
    assert!(
        share(&loose, |i| band(i) == 1, |v| v > 128) > 0.9,
        "orange is in when loose"
    );
    assert!(
        share(&loose, |i| band(i) == 3, |v| v > 0) < 0.01,
        "blue stays out"
    );
}

#[test]
fn colour_range_hues_and_tones() {
    let img = stripes();
    let greens = colour_range(&img, &Range::Hue(2), 0.3);
    assert!(share(&greens, |i| i % 80 / 20 == 2, |v| v > 200) > 0.99);
    assert!(share(&greens, |i| i % 80 / 20 != 2, |v| v > 0) < 0.01);
    let ramp = image(90, 4, |x, _| [x as f32 / 89.0; 3]);
    let dark = colour_range(&ramp, &Range::Shadows, 0.1);
    let light = colour_range(&ramp, &Range::Highlights, 0.1);
    assert!(dark[2] == 255 && dark[85] == 0 && light[85] == 255 && light[2] == 0);
}

/// Left half detailed and sharp, right half the same detail blurred away.
fn sharp_and_soft() -> Image {
    image(120, 80, |x, y| {
        let tex = if (x / 2 + y / 2) % 2 == 0 { 0.2 } else { 0.8 };
        let v = if x < 60 {
            tex
        } else {
            0.5 + (tex - 0.5) * 0.02
        };
        [v, v, v]
    })
}

#[test]
fn focus_area_picks_the_detailed_half() {
    let mask = focus_area(&sharp_and_soft(), 3.0, 1.0);
    let col = |i: usize| i % 120;
    assert!(
        share(&mask, |i| col(i) < 52, |v| v > 128) > 0.9,
        "sharp side"
    );
    assert!(
        share(&mask, |i| col(i) > 68, |v| v > 128) < 0.1,
        "soft side"
    );
}

fn landscape() -> Image {
    // Blue gradient sky with clouds over a noisy ground, 100 x 100.
    image(100, 100, |x, y| {
        if y < 55 {
            let cloud = ((x as f32 - 30.0).powi(2) / 3.0 + (y as f32 - 20.0).powi(2)).sqrt() < 9.0;
            if cloud {
                [0.95, 0.95, 0.97]
            } else {
                let t = y as f32 / 55.0;
                [0.3 + 0.35 * t, 0.5 + 0.3 * t, 0.95]
            }
        } else {
            let n = ((x * 31 + y * 17) % 13) as f32 / 13.0;
            [0.15 + 0.3 * n, 0.3 + 0.2 * n, 0.1 + 0.1 * n]
        }
    })
}

#[test]
fn select_sky_takes_sky_and_clouds_but_not_ground() {
    let mask = find_sky(&landscape()).unwrap();
    let above = |i: usize| i / 100 < 50;
    let below = |i: usize| i / 100 > 60;
    let n = |v: &f32| *v > 0.5;
    let top: Vec<f32> = mask
        .iter()
        .enumerate()
        .filter(|(i, _)| above(*i))
        .map(|(_, &v)| v)
        .collect();
    let ground: Vec<f32> = mask
        .iter()
        .enumerate()
        .filter(|(i, _)| below(*i))
        .map(|(_, &v)| v)
        .collect();
    assert!(top.iter().filter(|v| n(v)).count() as f32 / top.len() as f32 > 0.93);
    assert!(ground.iter().filter(|v| n(v)).count() as f32 / (ground.len() as f32) < 0.05);
}

#[test]
fn select_sky_says_so_when_there_is_none() {
    let ground = image(80, 80, |x, y| {
        let n = ((x * 31 + y * 17) % 13) as f32 / 13.0;
        [0.2 + 0.3 * n, 0.35 + 0.2 * n, 0.1]
    });
    assert!(find_sky(&ground).is_none());
    // Sky touching the top edge is required: a blue patch in the middle is not sky.
    let patch = image(80, 80, |x, y| {
        if (30..50).contains(&x) && (30..50).contains(&y) {
            [0.3, 0.5, 0.95]
        } else {
            [0.3, 0.2, 0.1]
        }
    });
    assert!(find_sky(&patch).is_none());
}

use photogon_core::segment::{Refine, refine};

/// A bright disc (radius 20) on dark, and a mask that is 4 px too big.
fn disc_and_rough_mask() -> (Image, Vec<u8>, Vec<bool>) {
    let d = |x: usize, y: usize| ((x as f32 - 32.0).powi(2) + (y as f32 - 32.0).powi(2)).sqrt();
    let img = image(64, 64, |x, y| {
        let v = (0.5 - (d(x, y) - 20.0)).clamp(0.0, 1.0) * 0.8 + 0.1;
        [v, v, v]
    });
    let rough = (0..64 * 64)
        .map(|i| if d(i % 64, i / 64) < 24.0 { 255 } else { 0 })
        .collect();
    let truth = (0..64 * 64).map(|i| d(i % 64, i / 64) < 20.0).collect();
    (img, rough, truth)
}

fn wrong(mask: &[u8], truth: &[bool]) -> usize {
    mask.iter()
        .zip(truth)
        .filter(|(m, t)| (**m > 127) != **t)
        .count()
}

#[test]
fn select_and_mask_pulls_a_rough_edge_onto_the_picture_edge() {
    let (img, rough, truth) = disc_and_rough_mask();
    let fitted = refine(
        &img,
        &rough,
        Refine {
            radius: 8.0,
            ..Refine::default()
        },
    );
    assert!(
        wrong(&fitted, &truth) * 3 < wrong(&rough, &truth),
        "{} vs {}",
        wrong(&fitted, &truth),
        wrong(&rough, &truth)
    );
}

#[test]
fn select_and_mask_sliders_move_smooth_sharpen_and_feather() {
    let (img, rough, _) = disc_and_rough_mask();
    let area = |m: &[u8]| m.iter().map(|&v| u32::from(v)).sum::<u32>();
    let base = area(&refine(&img, &rough, Refine::default()));
    assert_eq!(base, area(&rough), "no sliders, no change");
    let grown = area(&refine(
        &img,
        &rough,
        Refine {
            shift: 60.0,
            ..Refine::default()
        },
    ));
    let shrunk = area(&refine(
        &img,
        &rough,
        Refine {
            shift: -60.0,
            ..Refine::default()
        },
    ));
    assert!(shrunk < base && base < grown, "{shrunk} {base} {grown}");
    let soft = refine(
        &img,
        &rough,
        Refine {
            feather: 3.0,
            ..Refine::default()
        },
    );
    let mid = |m: &[u8]| m.iter().filter(|&&v| v > 20 && v < 235).count();
    assert!(mid(&soft) > 100, "feathering leaves soft pixels");
    let hard = refine(
        &img,
        &soft,
        Refine {
            contrast: 1.0,
            ..Refine::default()
        },
    );
    assert!(mid(&hard) < mid(&soft), "contrast hardens the edge");
}
