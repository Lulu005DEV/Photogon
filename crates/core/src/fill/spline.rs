//! The Smooth method: one curve through every stop and the middle of every
//! gap, both in colour and in place.
//!
//! The recipe and its figures come from the measurements of the psd-tools
//! project (MIT).

use super::mixing::{from_oklab, to_oklab};
use crate::color::to_f32;
use crate::fill::Stop;

/// How strongly the two ends pull, for place and for colour.
const END: [f32; 4] = [0.75, 0.45, 0.45, 0.45];
const PIECES: usize = 32;

/// A place on the ramp and its OKLab colour.
type Knot = [f32; 4];

fn halfway(a: Knot, b: Knot) -> Knot {
    std::array::from_fn(|i| (a[i] + b[i]) / 2.0)
}

/// Same colour on both sides, wherever they lie.
fn flat(chord: &Knot) -> bool {
    chord[1..].iter().all(|v| v.abs() < 1e-6)
}

/// The direction the curve takes through the knot between two chords.
fn tangent(before: Knot, after: Knot) -> Knot {
    let (a, b) = (before[0].max(0.0).sqrt(), after[0].max(0.0).sqrt());
    let share = if a + b > 0.0 { b / (a + b) } else { 0.5 };
    let level = flat(&before) || flat(&after);
    let pull = |chord: Knot, i: usize| if flat(&chord) { 0.0 } else { chord[i] };
    std::array::from_fn(|i| {
        if level && i > 0 {
            0.0
        } else {
            share * pull(before, i) + (1.0 - share) * pull(after, i)
        }
    })
}

/// Places and colours along the curve, in order.
pub fn trace(stops: &[Stop]) -> Vec<(f32, [f32; 3])> {
    let knot = |s: &Stop| {
        let c = to_f32(s.color);
        let [l, a, b] = to_oklab([c[0], c[1], c[2]]);
        [s.pos, l, a, b]
    };
    let mut knots: Vec<Knot> = Vec::new();
    for s in stops {
        let next = knot(s);
        if let Some(&last) = knots.last()
            && next[0] > last[0]
        {
            knots.push(halfway(last, next));
        }
        knots.push(next);
    }
    let chords: Vec<Knot> = knots
        .windows(2)
        .map(|w| std::array::from_fn(|i| w[1][i] - w[0][i]))
        .collect();
    let end = |c: &Knot| std::array::from_fn(|i| c[i] * END[i]);
    let (Some(first), Some(last)) = (chords.first(), chords.last()) else {
        return Vec::new();
    };
    let mut pulls: Vec<Knot> = vec![end(first)];
    pulls.extend(chords.windows(2).map(|w| tangent(w[0], w[1])));
    pulls.push(end(last));
    let mut out = Vec::with_capacity(chords.len() * (PIECES + 1));
    let mut reached = f32::MIN;
    for i in 0..chords.len() {
        for step in 0..=PIECES {
            let t = step as f32 / PIECES as f32;
            let (t2, t3) = (t * t, t * t * t);
            let at = |k: usize| {
                (2.0 * t3 - 3.0 * t2 + 1.0) * knots[i][k]
                    + (t3 - 2.0 * t2 + t) * pulls[i][k]
                    + (3.0 * t2 - 2.0 * t3) * knots[i + 1][k]
                    + (t3 - t2) * pulls[i + 1][k]
            };
            // The curve must not run backwards.
            reached = at(0).clamp(knots[i][0], knots[i + 1][0]).max(reached);
            out.push((reached, from_oklab([at(1), at(2), at(3)])));
        }
    }
    out
}

/// The colour at `t` of a traced curve.
pub fn at(curve: &[(f32, [f32; 3])], t: f32) -> [f32; 3] {
    let i = curve.partition_point(|p| p.0 <= t);
    match (curve.get(i.wrapping_sub(1)), curve.get(i)) {
        (Some(a), Some(b)) => {
            let u = (t - a.0) / (b.0 - a.0).max(1e-9);
            std::array::from_fn(|k| a.1[k] + (b.1[k] - a.1[k]) * u)
        }
        (Some(p), None) | (None, Some(p)) => p.1,
        (None, None) => [0.0; 3],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_meets_every_stop() {
        let stops = [
            Stop::new(0.0, [255, 0, 0, 255]),
            Stop::new(0.3, [0, 255, 0, 255]),
            Stop::new(1.0, [0, 0, 255, 255]),
        ];
        let curve = trace(&stops);
        for s in stops {
            let (c, want) = (at(&curve, s.pos), to_f32(s.color));
            let off = (0..3).map(|i| (c[i] - want[i]).abs()).fold(0.0, f32::max);
            assert!(off < 0.02, "{} {c:?}", s.pos);
        }
        assert!(curve.windows(2).all(|w| w[1].0 >= w[0].0));
    }
}
