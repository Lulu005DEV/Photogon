//! The points of smooth and rounded lines.

use egui::{Pos2, vec2};

/// Points on each stretch of a smooth line, and on each rounded corner.
const FINE: usize = 6;

/// The point `t` of the way from `b` to `c` on a Catmull-Rom curve.
fn between(p: [Pos2; 4], t: f32) -> Pos2 {
    let [a, b, c, d] = p.map(Pos2::to_vec2);
    let v = b * 2.0
        + (c - a) * t
        + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t * t
        + (b * 3.0 - a - c * 3.0 + d) * t * t * t;
    (v * 0.5).to_pos2()
}

/// A smooth line through `points`. A point given twice is a corner.
pub(super) fn smooth(points: &[Pos2], closed: bool) -> Vec<Pos2> {
    if let Some(i) = points.windows(2).position(|w| w[0] == w[1]) {
        let mut out = smooth(&points[..=i], false);
        out.extend(smooth(&points[i + 1..], false));
        return out;
    }
    let n = points.len();
    let Some(&last) = points.last() else {
        return Vec::new();
    };
    let at = |i: isize| {
        let n = n as isize;
        let i = if closed {
            i.rem_euclid(n)
        } else {
            i.clamp(0, n - 1)
        };
        points[i as usize]
    };
    let stretches = if closed { n } else { n - 1 };
    let mut out = Vec::new();
    for i in 0..stretches as isize {
        let four = [at(i - 1), at(i), at(i + 1), at(i + 2)];
        out.extend((0..FINE).map(|k| between(four, k as f32 / FINE as f32)));
    }
    if !closed {
        out.push(last);
    }
    out
}

/// Straight lines through `points` with rounded corners.
pub(super) fn rounded(points: &[Pos2], closed: bool, radius: f32) -> Vec<Pos2> {
    let n = points.len();
    let mut out = Vec::new();
    for (i, &p) in points.iter().enumerate() {
        if !closed && (i == 0 || i == n - 1) {
            out.push(p);
            continue;
        }
        let toward = |q: Pos2| {
            let way = q - p;
            let far = way.length().max(1e-3);
            p + way * (radius.min(far * 0.4) / far)
        };
        let (a, b) = (toward(points[(i + n - 1) % n]), toward(points[(i + 1) % n]));
        for k in 0..=FINE {
            let t = k as f32 / FINE as f32;
            out.push(a.lerp(p, t).lerp(p.lerp(b, t), t));
        }
    }
    out
}

pub(super) fn circle(c: Pos2, r: f32, from: f32, turns: f32) -> Vec<Pos2> {
    let n = 24;
    (0..=n)
        .map(|i| {
            let a = (from + turns * i as f32 / n as f32) * std::f32::consts::TAU;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

pub(super) fn pill(a: Pos2, b: Pos2, r: f32) -> Vec<Pos2> {
    let along = (b - a).angle() / std::f32::consts::TAU;
    let mut out = circle(b, r, along - 0.25, 0.5);
    out.extend(circle(a, r, along + 0.25, 0.5));
    out
}

pub(super) fn drop(c: Pos2, r: f32) -> Vec<Pos2> {
    let side = [(0.62, -0.5), (1.0, 0.2), (0.7, 0.82)];
    let tip = c - vec2(0.0, r * 1.55);
    let mut p = vec![tip];
    p.extend(side.iter().map(|s| c + vec2(-s.0, s.1) * r));
    p.push(c + vec2(0.0, r * 1.1));
    p.extend(side.iter().rev().map(|s| c + vec2(s.0, s.1) * r));
    p.push(tip);
    smooth(&p, false)
}

pub(super) fn lens(c: Pos2, w: f32, h: f32) -> Vec<Pos2> {
    let half = |s: f32| {
        [
            (-1.0, 0.0),
            (-0.5, -0.72),
            (0.0, -1.0),
            (0.5, -0.72),
            (1.0, 0.0),
        ]
        .map(|(x, y): (f32, f32)| c + vec2(x * w * s, y * h * s))
    };
    let mut out = smooth(&half(1.0), false);
    out.extend(smooth(&half(-1.0), false));
    out
}
