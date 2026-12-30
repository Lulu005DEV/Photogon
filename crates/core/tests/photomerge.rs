//! 0.3 Phase 18: panoramas from pictures of a made-up scene, taken by a
//! camera that is turned on the spot.

#![allow(clippy::unwrap_used)]

use photogon_core::composite::render;
use photogon_core::stacking::{Layout, Merge, combine, photomerge};
use photogon_core::text::FontLibrary;
use photogon_core::{Document, IRect};

/// Light from a direction: blobs of several sizes that look alike nowhere.
fn scene(x: f64, y: f64) -> [f32; 3] {
    let mut out = [0.45f64; 3];
    for (size, much) in [(0.31, 0.2), (0.11, 0.18), (0.045, 0.2), (0.021, 0.16)] {
        let (u, v) = (x / size, y / size);
        let (i, j) = (u.floor(), v.floor());
        let (fx, fy) = (u - i, v - j);
        let soft = |t: f64| t * t * (3.0 - 2.0 * t);
        for (k, c) in out.iter_mut().enumerate() {
            let at = |a: f64, b: f64| {
                let n = (a * 127.1 + b * 311.7 + k as f64 * 74.7 + size * 913.0).sin() * 43758.5453;
                n - n.floor() - 0.5
            };
            let top = at(i, j) + (at(i + 1.0, j) - at(i, j)) * soft(fx);
            let low = at(i, j + 1.0) + (at(i + 1.0, j + 1.0) - at(i, j + 1.0)) * soft(fx);
            *c += much * 2.0 * (top + (low - top) * soft(fy));
        }
    }
    out.map(|v| v.clamp(0.0, 1.0) as f32)
}

const FOCAL: f64 = 520.0;

/// A picture taken with the camera turned to the right by `yaw` and down by
/// `pitch`, `dim` of it lost at the corners.
fn shot(yaw: f64, pitch: f64, dim: f64) -> Document {
    let (w, h) = (560i32, 420i32);
    let mut doc = Document::new(w as u32, h as u32, Some([255; 4]));
    let px: Vec<[f32; 4]> = (0..w * h)
        .map(|i| {
            let (x, y) = (
                (f64::from(i % w) + 0.5 - f64::from(w) / 2.0) / FOCAL,
                (f64::from(i / w) + 0.5 - f64::from(h) / 2.0) / FOCAL,
            );
            let (s, c) = pitch.sin_cos();
            let (y1, z1) = (y * c + s, c - y * s);
            let (s, c) = yaw.sin_cos();
            let (x2, z2) = (x * c + z1 * s, z1 * c - x * s);
            let v = scene(x2.atan2(z2), y1.atan2(x2.hypot(z2)));
            let r2 = (x * x + y * y) * (FOCAL * FOCAL) / (280.0f64 * 280.0);
            let light = (1.0 - dim * r2) as f32;
            let lit = |v: f32| {
                let l = photogon_core::transfer::srgb_to_linear(v) * light;
                photogon_core::transfer::linear_to_srgb(l)
            };
            [lit(v[0]), lit(v[1]), lit(v[2]), 1.0]
        })
        .collect();
    doc.active_layer_mut()
        .unwrap()
        .write_canvas(IRect::new(0, 0, w, h), &px);
    doc
}

fn merged(shots: &[(f64, f64)], how: Merge, dim: f64) -> (Document, Vec<String>) {
    let list: Vec<(String, Document)> = shots
        .iter()
        .enumerate()
        .map(|(i, (yaw, pitch))| (format!("{i}.png"), shot(*yaw, *pitch, dim)))
        .collect();
    let mut doc = combine(&list).unwrap();
    let ids = doc.root().to_vec();
    let notes = photomerge(&mut doc, &ids, &how, &mut FontLibrary::new(Vec::new())).unwrap();
    (doc, notes)
}

/// How unlike the scene the panorama is on average, wherever it is solid. The
/// two are laid on each other first.
fn off(doc: &Document, spread: impl Fn(f64, f64) -> (f64, f64)) -> f64 {
    let all = render(doc, doc.canvas());
    let (w, h) = (doc.width as i32, doc.height as i32);
    let mean = |dx: f64, dy: f64, step: usize| {
        let (mut sum, mut n) = (0.0, 0.0);
        for y in (0..h).step_by(step) {
            for x in (0..w).step_by(step) {
                let p = all[(y * w + x) as usize];
                if p[3] < 1.0 {
                    continue;
                }
                let (a, b) = spread(
                    (f64::from(x) + 0.5 - f64::from(w) / 2.0 + dx) / FOCAL,
                    (f64::from(y) + 0.5 - f64::from(h) / 2.0 + dy) / FOCAL,
                );
                let s = scene(a, b);
                sum += (0..3).map(|k| f64::from((p[k] - s[k]).abs())).sum::<f64>() / 3.0;
                n += 1.0;
            }
        }
        sum / f64::max(n, 1.0)
    };
    let mut best = (f64::MAX, 0.0, 0.0);
    let mut reach = 24.0;
    let (mut cx, mut cy) = (0.0, 0.0);
    while reach > 0.4 {
        for j in -3..=3 {
            for i in -3..=3 {
                let (dx, dy) = (
                    cx + f64::from(i) * reach / 3.0,
                    cy + f64::from(j) * reach / 3.0,
                );
                let m = mean(dx, dy, 13);
                if m < best.0 {
                    best = (m, dx, dy);
                }
            }
        }
        (cx, cy) = (best.1, best.2);
        reach *= 0.45;
    }
    mean(cx, cy, 5)
}

#[test]
fn a_row_of_pictures_lies_on_a_cylinder() {
    let how = Merge {
        layout: Layout::Cylindrical,
        ..Merge::default()
    };
    let (doc, notes) = merged(&[(-0.6, 0.02), (0.0, -0.02), (0.55, 0.01)], how, 0.0);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(doc.root().len(), 3);
    let wide = f64::from(doc.width) / FOCAL;
    assert!((wide - 2.13).abs() < 0.08, "{wide} radians wide");
    let d = off(&doc, |x, y| (x, y.atan()));
    assert!(d < 0.03, "unlike the scene by {d}");
}

#[test]
fn two_rows_lie_on_a_sphere_and_auto_keeps_narrow_views_flat() {
    let how = |layout| Merge {
        layout,
        ..Merge::default()
    };
    let rows = [(-0.3, -0.28), (0.3, -0.28), (-0.3, 0.28), (0.3, 0.28)];
    let (doc, _) = merged(&rows, how(Layout::Spherical), 0.0);
    let d = off(&doc, |x, y| (x, y));
    assert!(d < 0.035, "unlike the scene by {d}");
    let (doc, _) = merged(&[(-0.2, 0.0), (0.2, 0.0)], how(Layout::Auto), 0.0);
    let d = off(&doc, |x, y| (x.atan(), y.atan2(x.hypot(1.0))));
    assert!(d < 0.03, "a plane: {d}");
}

#[test]
fn dark_corners_are_lit_and_empty_edges_filled() {
    let mut how = Merge {
        layout: Layout::Cylindrical,
        blend: false,
        ..Merge::default()
    };
    let shots = [(-0.55, 0.0), (0.0, 0.0), (0.5, 0.0)];
    let flat = |x: f64, y: f64| (x, y.atan());
    let (dark, _) = merged(&shots, how, 0.4);
    how.vignette = true;
    let (light, _) = merged(&shots, how, 0.4);
    let (a, b) = (off(&dark, flat), off(&light, flat));
    assert!(b < a * 0.5, "{a} and then {b}");
    how.fill = true;
    how.blend = true;
    let (full, notes) = merged(&shots, how, 0.0);
    assert!(notes.is_empty(), "{notes:?}");
    let px = render(&full, full.canvas());
    assert!(px.iter().all(|p| p[3] > 0.999), "no empty corner is left");
}
