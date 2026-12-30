//! Crop and Straighten Photos: several photos lying on a scanner's glass, each
//! cut out and turned upright.

use rayon::prelude::*;

use super::crop_turned::{TurnedCrop, crop_turned};
use crate::composite::render_look;
use crate::doc::Document;
use crate::geom::IRect;
use crate::text::FontLibrary;

/// The longest side of the copy the photos are looked for in.
const SIDE: i32 = 1000;

struct Small {
    w: usize,
    h: usize,
    /// Pixels of the picture to one of these.
    step: i32,
    /// What is not the empty glass.
    on: Vec<bool>,
}

/// Pixels that differ from the glass, which is what most of the edge shows.
fn small(doc: &Document) -> Small {
    let step = (doc.width.max(doc.height) as i32 + SIDE - 1) / SIDE;
    let (w, h) = (doc.width as i32 / step, doc.height as i32 / step);
    let rows: Vec<Vec<[f32; 3]>> = (0..h)
        .into_par_iter()
        .map(|y| {
            let px = render_look(doc, IRect::new(0, y * step, w * step, step));
            (0..w as usize)
                .map(|x| {
                    let mut sum = [0.0f32; 3];
                    for r in px.chunks_exact((w * step) as usize) {
                        for p in &r[x * step as usize..(x + 1) * step as usize] {
                            // Clear counts as white.
                            (0..3).for_each(|k| sum[k] += p[k] * p[3] + 1.0 - p[3]);
                        }
                    }
                    sum.map(|v| v / (step * step) as f32)
                })
                .collect()
        })
        .collect();
    let (w, h) = (w as usize, h as usize);
    let px: Vec<[f32; 3]> = rows.into_iter().flatten().collect();
    let edge = (0..w * h).filter(|i| {
        let (x, y) = (i % w, i / w);
        x < 2 || y < 2 || x + 2 >= w || y + 2 >= h
    });
    let edge: Vec<[f32; 3]> = edge.map(|i| px[i]).collect();
    let middle = |k: usize| {
        let mut v: Vec<f32> = edge.iter().map(|p| p[k]).collect();
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(1.0)
    };
    let glass = [middle(0), middle(1), middle(2)];
    let off = |p: &[f32; 3]| (0..3).map(|k| (p[k] - glass[k]).abs()).fold(0.0, f32::max);
    Small {
        w,
        h,
        step,
        on: px.iter().map(|p| off(p) > 0.07).collect(),
    }
}

/// The pieces that hang together, larger than a hundredth of the picture.
fn pieces(s: &Small) -> Vec<Vec<(f64, f64)>> {
    let (w, h) = (s.w as i64, s.h as i64);
    let mut seen = vec![false; s.on.len()];
    let mut out = Vec::new();
    for i in 0..s.on.len() {
        if seen[i] || !s.on[i] {
            continue;
        }
        let (mut open, mut edge, mut count) = (vec![i], Vec::new(), 0usize);
        seen[i] = true;
        while let Some(i) = open.pop() {
            count += 1;
            let (x, y) = (i as i64 % w, i as i64 / w);
            let mut inside = true;
            // Two pixels far, so that a light line does not cut a photo.
            for (dx, dy) in [
                (1, 0),
                (-1, 0),
                (0, 1),
                (0, -1),
                (2, 0),
                (-2, 0),
                (0, 2),
                (0, -2),
            ] {
                let (a, b) = (x + dx, y + dy);
                if a < 0 || b < 0 || a >= w || b >= h || !s.on[(b * w + a) as usize] {
                    inside = false;
                    continue;
                }
                let n = (b * w + a) as usize;
                if !seen[n] {
                    seen[n] = true;
                    open.push(n);
                }
            }
            if !inside {
                edge.push((x as f64 + 0.5, y as f64 + 0.5));
            }
        }
        if count * 100 > s.on.len() {
            out.push(edge);
        }
    }
    out
}

/// The corners of the smallest shape without dents round the points.
fn hull(mut p: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    p.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let turn = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let half = |list: &mut dyn Iterator<Item = (f64, f64)>| {
        let mut out: Vec<(f64, f64)> = Vec::new();
        for q in list {
            while out.len() > 1 && turn(out[out.len() - 2], out[out.len() - 1], q) <= 0.0 {
                out.pop();
            }
            out.push(q);
        }
        out.pop();
        out
    };
    let mut out = half(&mut p.iter().copied());
    out.extend(half(&mut p.iter().rev().copied()));
    out
}

/// The smallest turned box round the points: middle, size and angle in
/// radians, less than an eighth of a turn.
fn boxed(points: &[(f64, f64)]) -> ((f64, f64), (f64, f64), f64) {
    let mut best = ((0.0, 0.0), (0.0, 0.0), 0.0);
    let mut least = f64::MAX;
    let fit = |angle: f64| {
        let (sin, cos) = angle.sin_cos();
        let (mut a, mut b) = ((f64::MAX, f64::MIN), (f64::MAX, f64::MIN));
        for (x, y) in points {
            let (u, v) = (x * cos + y * sin, y * cos - x * sin);
            a = (a.0.min(u), a.1.max(u));
            b = (b.0.min(v), b.1.max(v));
        }
        let (u, v) = ((a.0 + a.1) / 2.0, (b.0 + b.1) / 2.0);
        let middle = (u * cos - v * sin, u * sin + v * cos);
        (middle, (a.1 - a.0, b.1 - b.0))
    };
    for i in -450..450 {
        let angle = f64::from(i).to_radians() / 10.0;
        let (middle, size) = fit(angle);
        let area = size.0 * size.1;
        if area < least {
            (least, best) = (area, (middle, size, angle));
        }
    }
    best
}

/// The photos in the picture, each as a turned crop. Left to right, row by
/// row.
pub fn find_photos(doc: &Document) -> Vec<TurnedCrop> {
    let s = small(doc);
    let step = f64::from(s.step);
    let mut found: Vec<TurnedCrop> = pieces(&s)
        .into_iter()
        .filter_map(|edge| {
            let (c, size, angle) = boxed(&hull(edge));
            // A little less, so that nothing of the glass is left.
            let side = |v: f64| ((v - 0.6) * step).round() as i32;
            let size = (side(size.0), side(size.1));
            (size.0 > 8 && size.1 > 8).then_some(TurnedCrop {
                centre: (c.0 * step, c.1 * step),
                size,
                angle,
            })
        })
        .collect();
    let tall = f64::from(doc.height) / 5.0;
    found.sort_by_key(|t| ((t.centre.1 / tall) as i64, t.centre.0 as i64));
    found
}

/// Every photo as a document of its own.
pub fn crop_photos(doc: &Document, fonts: &mut FontLibrary) -> Vec<Document> {
    let mut plain = doc.clone();
    plain.flatten_image();
    find_photos(&plain)
        .into_iter()
        .filter_map(|area| {
            let mut one = plain.clone();
            one.selection = None;
            crop_turned(&mut one, area, true, false, fonts).then_some(one)
        })
        .collect()
}
