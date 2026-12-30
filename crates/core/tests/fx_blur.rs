//! Lens, Shape, Radial, Surface and Smart blur.

#![allow(clippy::unwrap_used)]

use photogon_core::Document;
use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::filter::{self, Filter};

const SIZE: i32 = 81;
const DIM: u32 = 81;

fn black() -> Document {
    Document::new(DIM, DIM, Some([0, 0, 0, 255]))
}

/// A white block 7 pixels wide: a single pixel would spread to almost nothing.
fn dot(d: &mut Document, x: i32, y: i32) {
    let layer = d.active_layer_mut().unwrap();
    for dy in -3..=3 {
        for dx in -3..=3 {
            layer.pixels.set8(x + dx, y + dy, [255, 255, 255, 255]);
        }
    }
}

fn run(d: &mut Document, kind: FxKind, set: &[(usize, f32)]) {
    let mut fx = Fx::new(kind);
    for &(i, v) in set {
        fx.values[i] = v;
    }
    let id = d.active.unwrap();
    assert!(filter::apply_to_layer(d, id, Filter::Fx(fx)));
}

fn level(d: &Document, x: i32, y: i32) -> f32 {
    f32::from(d.active_layer().unwrap().pixels.get8(x, y)[0])
}

/// How many pixels the blurred dot reached, and their total light.
fn footprint(d: &Document) -> (usize, f32) {
    let mut count = 0;
    let mut light = 0.0;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let v = level(d, x, y);
            if v > 12.0 {
                count += 1;
            }
            light += v;
        }
    }
    (count, light)
}

#[test]
fn shape_blur_spreads_a_dot_over_the_shape_and_keeps_its_light() {
    let mut circle = black();
    dot(&mut circle, 40, 40);
    run(&mut circle, FxKind::ShapeBlur, &[(0, 12.0), (1, 0.0)]);
    let (n, light) = footprint(&circle);
    // A disc of radius 12 covers about 452 pixels.
    assert!((300..=700).contains(&n), "{n}");
    assert!(light > 8000.0, "{light}");
    let mut square = black();
    dot(&mut square, 40, 40);
    run(&mut square, FxKind::ShapeBlur, &[(0, 12.0), (1, 2.0)]);
    let (m, _) = footprint(&square);
    // A square whose corners touch the circle covers about 288 pixels.
    assert!(m < n, "square {m} not smaller than circle {n}");
}

/// The light in a 5 by 5 box around a point.
fn near(d: &Document, cx: i32, cy: i32) -> f32 {
    (-2..=2)
        .flat_map(|dy| (-2..=2).map(move |dx| (dx, dy)))
        .map(|(dx, dy)| level(d, cx + dx, cy + dy))
        .sum()
}

#[test]
fn star_and_triangle_blur_keep_their_points_up() {
    let mut star = black();
    dot(&mut star, 40, 40);
    run(&mut star, FxKind::ShapeBlur, &[(0, 24.0), (1, 8.0)]);
    // One star point reaches straight up; straight down is the gap between two.
    assert!(near(&star, 40, 24) > 5.0 * near(&star, 40, 56).max(1.0));
    let mut triangle = black();
    dot(&mut triangle, 40, 40);
    run(&mut triangle, FxKind::ShapeBlur, &[(0, 24.0), (1, 1.0)]);
    // A triangle with its tip up is wide at the bottom and narrow at the top.
    assert!(near(&triangle, 28, 52) > 3.0 * near(&triangle, 28, 28).max(1.0));
}

#[test]
fn lens_blur_makes_bright_spots_stand_out_more_than_a_plain_blur() {
    let mut boosted = black();
    dot(&mut boosted, 40, 40);
    run(&mut boosted, FxKind::LensBlur, &[(0, 10.0), (3, 100.0)]);
    let mut plain = black();
    dot(&mut plain, 40, 40);
    run(&mut plain, FxKind::LensBlur, &[(0, 10.0), (3, 0.0)]);
    assert!(footprint(&boosted).1 > footprint(&plain).1 * 1.5);
    assert!(level(&boosted, 40, 40) > level(&plain, 40, 40));
}

#[test]
fn radial_spin_smears_along_the_circle_and_zoom_along_the_radius() {
    let mut spin = black();
    dot(&mut spin, 60, 40);
    run(
        &mut spin,
        FxKind::RadialBlur,
        &[(0, 40.0), (1, 0.0), (4, 2.0)],
    );
    // Along the circle (up or down) the dot smears; along the radius it does not.
    assert!(level(&spin, 60, 34) > 30.0, "{}", level(&spin, 60, 34));
    assert!(level(&spin, 72, 40) < 3.0);
    let mut zoom = black();
    dot(&mut zoom, 60, 40);
    run(
        &mut zoom,
        FxKind::RadialBlur,
        &[(0, 60.0), (1, 1.0), (4, 2.0)],
    );
    assert!(level(&zoom, 66, 40) > 15.0, "{}", level(&zoom, 66, 40));
    assert!(level(&zoom, 52, 40) < 3.0);
    assert!(level(&zoom, 60, 30) < 3.0);
}

#[test]
fn the_centre_of_a_radial_blur_stays_put() {
    let mut d = black();
    dot(&mut d, 40, 40);
    run(&mut d, FxKind::RadialBlur, &[(0, 80.0), (1, 0.0), (4, 2.0)]);
    assert!(level(&d, 40, 40) > 200.0, "{}", level(&d, 40, 40));
}

fn noisy_step() -> Document {
    let mut d = Document::new(DIM, DIM, Some([90, 90, 90, 255]));
    let layer = d.active_layer_mut().unwrap();
    for y in 0..SIZE {
        for x in 0..SIZE {
            let base = if x < 40 { 60 } else { 200 };
            let jitter = (x * 7 + y * 13) % 9 - 4;
            let v = (base + jitter) as u8;
            layer.pixels.set8(x, y, [v, v, v, 255]);
        }
    }
    d
}

fn rough(d: &Document, x0: i32, x1: i32) -> f32 {
    let mut sum = 0.0;
    let mut n = 0.0;
    for y in 10..70 {
        for x in x0..x1 {
            sum += (level(d, x, y) - level(d, x + 1, y)).abs();
            n += 1.0;
        }
    }
    sum / n
}

#[test]
fn surface_blur_smooths_flat_areas_but_keeps_the_edge() {
    let mut d = noisy_step();
    let before = rough(&d, 5, 30);
    run(&mut d, FxKind::SurfaceBlur, &[(0, 6.0), (1, 30.0)]);
    assert!(
        rough(&d, 5, 30) < before * 0.6,
        "{} {}",
        rough(&d, 5, 30),
        before
    );
    // The step is still a step: the two sides stay far apart.
    assert!(level(&d, 42, 40) - level(&d, 37, 40) > 120.0);
}

#[test]
fn smart_blur_edge_only_shows_the_edge_and_nothing_else() {
    let mut d = noisy_step();
    run(&mut d, FxKind::SmartBlur, &[(0, 4.0), (1, 20.0), (2, 1.0)]);
    assert!(level(&d, 40, 40) > 120.0, "{}", level(&d, 40, 40));
    assert!(level(&d, 10, 40) < 5.0, "{}", level(&d, 10, 40));
    assert!(level(&d, 70, 40) < 5.0);
}

#[test]
fn blurs_keep_a_transparent_layer_edge_inside_the_working_area() {
    let mut d = Document::new(30, 30, None);
    let layer = d.active_layer_mut().unwrap();
    layer.pixels.set8(15, 15, [255, 0, 0, 255]);
    let id = d.active.unwrap();
    let fx = Fx::new(FxKind::LensBlur);
    assert!(filter::apply_to_layer(&mut d, id, Filter::Fx(fx)));
    // Light spread outwards, still red, and not brighter than it started.
    let p = d.layer(id).unwrap().pixels.get8(18, 15);
    assert!(p[3] > 0 && p[0] >= p[1]);
}
