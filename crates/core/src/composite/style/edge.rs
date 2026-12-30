//! How far every pixel lies from the edge of a shape, read off the shape's
//! coverage: a pixel that is 70 % covered says that the edge runs 0.2 pixels
//! outside its middle. So a soft edge has its boundary everywhere along it,
//! which is how Photoshop strokes it (worked out from its pictures by the
//! psd-tools project, MIT).

use rayon::prelude::*;

use crate::filter::distance::distance_to;

/// A soft pixel's place on the edge is rounded to one of this many steps.
const STEPS: usize = 16;

fn full(a: f32) -> bool {
    a >= 0.998
}

fn none(a: f32) -> bool {
    a <= 0.002
}

/// Whether the pixel is fully covered and next to one that is not at all, or
/// the other way round.
fn hard(alpha: &[f32], w: usize, i: usize) -> bool {
    let a = alpha[i];
    if !full(a) && !none(a) {
        return false;
    }
    let x = i % w;
    let around = [
        (x > 0).then(|| i - 1),
        (x + 1 < w).then_some(i + 1),
        i.checked_sub(w),
        (i + w < alpha.len()).then_some(i + w),
    ];
    let mut near = around.into_iter().flatten();
    near.any(|n| {
        if full(a) {
            none(alpha[n])
        } else {
            full(alpha[n])
        }
    })
}

/// The distance to a hard edge, between two pixels: negative inside.
fn hard_distance(alpha: &[f32], w: usize, h: usize) -> Vec<f32> {
    let inside: Vec<bool> = alpha.iter().map(|&a| a >= 0.5).collect();
    let outside: Vec<bool> = inside.iter().map(|v| !v).collect();
    let (to_in, to_out) = (distance_to(&inside, w, h), distance_to(&outside, w, h));
    let each = to_in.iter().zip(&to_out).zip(&inside);
    each.map(|((a, b), inside)| if *inside { 0.5 - b } else { a - 0.5 })
        .collect()
}

/// Distance from the edge of `alpha`, negative inside.
pub(super) fn signed_distance(alpha: &[f32], w: usize, h: usize) -> Vec<f32> {
    let soft: Vec<bool> = alpha.iter().map(|&a| !full(a) && !none(a)).collect();
    if !soft.contains(&true) {
        return hard_distance(alpha, w, h);
    }
    let step = |a: f32| ((a * STEPS as f32) as usize).min(STEPS - 1);
    let mut used = [false; STEPS];
    for (&a, &s) in alpha.iter().zip(&soft) {
        used[step(a)] |= s;
    }
    // For every place on the edge a soft pixel can claim, how far the nearest
    // such pixel is.
    let fields: Vec<(f32, Vec<f32>)> = (0..STEPS)
        .into_par_iter()
        .filter(|&k| used[k])
        .map(|k| {
            let own: Vec<bool> = alpha
                .iter()
                .zip(&soft)
                .map(|(&a, &s)| s && step(a) == k)
                .collect();
            let near = 0.5 - (k as f32 + 0.5) / STEPS as f32;
            (near, distance_to(&own, w, h))
        })
        .collect();
    let mut out: Vec<f32> = (0..alpha.len())
        .map(|i| {
            if soft[i] {
                return 0.5 - alpha[i];
            }
            let inside = full(alpha[i]);
            let far = fields
                .iter()
                .map(|(near, d)| if inside { d[i] - near } else { d[i] + near });
            let best = far.fold(f32::MAX, f32::min);
            if inside { -best } else { best }
        })
        .collect();
    let edges: Vec<bool> = (0..alpha.len()).map(|i| hard(alpha, w, i)).collect();
    if edges.contains(&true) {
        // Next to a hard stretch of the edge its own distance is the better
        // one.
        let (to_hard, to_soft) = (distance_to(&edges, w, h), distance_to(&soft, w, h));
        for (i, d) in hard_distance(alpha, w, h).into_iter().enumerate() {
            if !soft[i] && to_hard[i] < to_soft[i] {
                out[i] = d;
            }
        }
    }
    out
}

/// How much of a pixel `distance` from the edge lies between `low` and
/// `high`.
pub(super) fn band(distance: f32, low: f32, high: f32) -> f32 {
    (high - distance + 0.5).clamp(0.0, 1.0) * (distance - low + 0.5).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hard_edge_runs_between_two_pixels() {
        let alpha = [0.0, 0.0, 1.0, 1.0];
        assert_eq!(signed_distance(&alpha, 4, 1), [1.5, 0.5, -0.5, -1.5]);
    }

    #[test]
    fn a_half_covered_pixel_puts_the_edge_through_its_middle() {
        let d = signed_distance(&[0.0, 0.0, 0.5, 1.0, 1.0], 5, 1);
        let want = [2.0, 1.0, 0.0, -1.0, -2.0];
        assert!(
            d.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.04),
            "{d:?}"
        );
        // Two pixels outside: one whole and two halves.
        let line: Vec<f32> = d.iter().map(|d| band(*d, 0.0, 1.0)).collect();
        assert!((line[2] - 0.5).abs() < 0.04 && (line[1] - 0.5).abs() < 0.04);
    }

    #[test]
    fn a_long_fade_is_all_edge() {
        let fade: Vec<f32> = (0..16).map(|i| i as f32 / 15.0).collect();
        let d = signed_distance(&fade, 16, 1);
        assert!(d[1..15].iter().all(|d| d.abs() <= 0.5), "{d:?}");
    }
}
