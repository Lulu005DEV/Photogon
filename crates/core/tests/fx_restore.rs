//! Smart Sharpen, Reduce Noise, Dust & Scratches and Despeckle.

#![allow(clippy::unwrap_used)]

use photogon_core::Document;
use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::filter::{self, Filter};

const N: i32 = 64;
const DIM: u32 = 64;

fn grey(v: u8) -> Document {
    Document::new(DIM, DIM, Some([v, v, v, 255]))
}

fn set(d: &mut Document, x: i32, y: i32, c: [u8; 3]) {
    d.active_layer_mut()
        .unwrap()
        .pixels
        .set8(x, y, [c[0], c[1], c[2], 255]);
}

fn apply(d: &mut Document, filter: Filter) {
    let id = d.active.unwrap();
    assert!(filter::apply_to_layer(d, id, filter));
}

fn run(d: &mut Document, kind: FxKind, settings: &[(usize, f32)]) {
    let mut fx = Fx::new(kind);
    for &(i, v) in settings {
        fx.values[i] = v;
    }
    apply(d, Filter::Fx(fx));
}

fn level(d: &Document, x: i32, y: i32) -> f32 {
    f32::from(d.active_layer().unwrap().pixels.get8(x, y)[0])
}

/// Grey with a repeatable jitter of plus or minus 12 levels; the right half
/// is lighter when `step` is set.
fn noisy(step: bool) -> Document {
    let mut d = grey(70);
    for y in 0..N {
        for x in 0..N {
            let jitter = ((x * 37 + y * 91 + x * y) % 25) - 12;
            let base = if step && x >= N / 2 { 200 } else { 70 };
            let v = (base + jitter).clamp(0, 255) as u8;
            set(&mut d, x, y, [v, v, v]);
        }
    }
    d
}

fn spread(d: &Document, x0: i32, x1: i32) -> f32 {
    let values: Vec<f32> = (10..54)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .map(|(x, y)| level(d, x, y))
        .collect();
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32).sqrt()
}

#[test]
fn reduce_noise_calms_flat_areas_and_keeps_the_edge() {
    let mut d = noisy(true);
    let before = spread(&d, 4, 26);
    run(
        &mut d,
        FxKind::ReduceNoise,
        &[(0, 8.0), (1, 40.0), (2, 0.0), (3, 0.0)],
    );
    let after = spread(&d, 4, 26);
    assert!(after < before * 0.5, "{after} vs {before}");
    assert!(level(&d, N / 2 + 3, 30) - level(&d, N / 2 - 4, 30) > 100.0);
}

/// How far red and green drift apart along a row, summed.
fn colour_drift(d: &Document) -> i32 {
    (20..40)
        .map(|x| {
            let p = d.active_layer().unwrap().pixels.get8(x, 30);
            (i32::from(p[0]) - i32::from(p[1])).abs()
        })
        .sum()
}

#[test]
fn reduce_noise_can_smooth_colour_noise_alone() {
    let mut d = grey(100);
    for y in 0..N {
        for x in 0..N {
            let n = ((x * 29 + y * 53) % 41) - 20;
            set(&mut d, x, y, [(100 + n) as u8, (100 - n) as u8, 100]);
        }
    }
    let before = colour_drift(&d);
    run(
        &mut d,
        FxKind::ReduceNoise,
        &[(0, 0.0), (2, 100.0), (3, 0.0)],
    );
    assert!(
        colour_drift(&d) * 2 < before,
        "{} vs {before}",
        colour_drift(&d)
    );
}

/// A soft edge: the left half dark, the right light, blurred.
fn soft_edge() -> Document {
    let mut d = grey(60);
    for y in 0..N {
        for x in N / 2..N {
            set(&mut d, x, y, [180, 180, 180]);
        }
    }
    apply(&mut d, Filter::GaussianBlur { radius: 2.0 });
    d
}

fn steepest(d: &Document) -> f32 {
    (1..N - 1)
        .map(|x| (level(d, x + 1, 30) - level(d, x, 30)).abs())
        .fold(0.0, f32::max)
}

#[test]
fn smart_sharpen_steepens_a_soft_edge_and_amount_matters() {
    let soft = steepest(&soft_edge());
    let mut gentle = soft_edge();
    run(
        &mut gentle,
        FxKind::SmartSharpen,
        &[(0, 60.0), (1, 2.0), (4, 0.0)],
    );
    let mut strong = soft_edge();
    run(
        &mut strong,
        FxKind::SmartSharpen,
        &[(0, 250.0), (1, 2.0), (4, 0.0)],
    );
    assert!(steepest(&gentle) > soft * 1.1);
    assert!(steepest(&strong) > steepest(&gentle));
}

#[test]
fn smart_sharpen_can_ignore_noise() {
    let mut loud = noisy(false);
    run(
        &mut loud,
        FxKind::SmartSharpen,
        &[(0, 200.0), (1, 1.0), (4, 0.0)],
    );
    let mut quiet = noisy(false);
    run(
        &mut quiet,
        FxKind::SmartSharpen,
        &[(0, 200.0), (1, 1.0), (4, 100.0)],
    );
    assert!(spread(&quiet, 4, 60) < spread(&loud, 4, 60) * 0.7);
}

/// A soft edge between dark and a very light plateau.
fn light_edge() -> Document {
    let mut d = grey(60);
    for y in 0..N {
        for x in N / 2..N {
            set(&mut d, x, y, [225, 225, 225]);
        }
    }
    apply(&mut d, Filter::GaussianBlur { radius: 2.0 });
    d
}

fn brightest(d: &Document) -> f32 {
    (N / 2..N).map(|x| level(d, x, 30)).fold(0.0, f32::max)
}

#[test]
fn smart_sharpen_can_fade_out_its_effect_in_highlights() {
    let mut open = light_edge();
    let mut faded = light_edge();
    run(
        &mut open,
        FxKind::SmartSharpen,
        &[(0, 250.0), (1, 2.0), (4, 0.0), (6, 0.0)],
    );
    run(
        &mut faded,
        FxKind::SmartSharpen,
        &[(0, 250.0), (1, 2.0), (4, 0.0), (6, 100.0)],
    );
    // Pixels already light are left alone; the overshoot is smaller.
    assert!(brightest(&open) > 240.0, "{}", brightest(&open));
    assert!(
        brightest(&faded) < brightest(&open) - 4.0,
        "{}",
        brightest(&faded)
    );
}

#[test]
fn smart_sharpen_works_for_lens_and_motion_blur_removal() {
    for (remove, angle) in [(1.0, 0.0), (2.0, 0.0)] {
        let mut d = soft_edge();
        run(
            &mut d,
            FxKind::SmartSharpen,
            &[(0, 150.0), (1, 2.0), (2, remove), (3, angle)],
        );
        assert!(steepest(&d) > steepest(&soft_edge()), "remove {remove}");
    }
}

#[test]
fn dust_and_scratches_removes_specks_but_keeps_real_shapes() {
    let mut d = grey(90);
    set(&mut d, 20, 20, [255, 255, 255]);
    set(&mut d, 21, 20, [250, 250, 250]);
    for y in 40..50 {
        for x in 40..50 {
            set(&mut d, x, y, [200, 200, 200]);
        }
    }
    run(&mut d, FxKind::DustScratches, &[(0, 3.0), (1, 20.0)]);
    assert!(level(&d, 20, 20) < 100.0, "{}", level(&d, 20, 20));
    assert!(level(&d, 45, 45) > 190.0);
    // A change smaller than the threshold is left alone.
    let mut e = grey(90);
    set(&mut e, 20, 20, [100, 100, 100]);
    run(&mut e, FxKind::DustScratches, &[(0, 3.0), (1, 30.0)]);
    assert_eq!(level(&e, 20, 20), 100.0);
}

#[test]
fn despeckle_cleans_flat_areas_and_leaves_hard_edges() {
    let mut d = grey(60);
    for y in 0..N {
        for x in N / 2..N {
            set(&mut d, x, y, [190, 190, 190]);
        }
    }
    set(&mut d, 10, 30, [140, 140, 140]);
    run(&mut d, FxKind::Despeckle, &[]);
    assert!(level(&d, 10, 30) < 70.0, "{}", level(&d, 10, 30));
    assert!(level(&d, N / 2, 30) > 185.0 && level(&d, N / 2 - 1, 30) < 65.0);
}
