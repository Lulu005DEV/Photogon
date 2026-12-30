//! The exact edge of a selection. Something else said roughly what is chosen;
//! here every pixel along the edge gets just as much as it holds of what is
//! inside. Then nothing of it stays behind when the selection is moved.

use rayon::prelude::*;

use super::rim::{both_sides, depths, mix};

/// How much of each pixel belongs to what is `on`, 0 to 1. Only pixels up to
/// `band` steps from the edge are looked at; the others are all or nothing.
/// `faint` gives the values where both sides look the same.
pub(crate) fn exact_edge<const N: usize>(
    px: impl Fn(usize) -> [f32; N] + Sync,
    on: &[bool],
    size: (usize, usize),
    band: u8,
    faint: impl Fn(usize) -> f32 + Sync,
) -> Vec<f32> {
    let depth = depths(on, size, band);
    // The deeper a pixel, the purer its color.
    let purity: Vec<f32> = (0..=band)
        .map(|d| match d {
            0 => 1.0,
            d => (f32::from(d) / f32::from(band + 1)).powi(4),
        })
        .collect();
    let weigh = |j: usize| (on[j], purity[usize::from(depth[j])]);
    let reach = usize::from(band) + 2;
    let whole = |i: usize| f32::from(u8::from(on[i]));
    let share = |i: usize| {
        let Some((front, back)) = both_sides(&px, weigh, size, i, reach) else {
            return whole(i);
        };
        let mix = mix(&px(i), &front, &back);
        match () {
            () if mix.is_faint() => faint(i),
            () if mix.is_other() => whole(i),
            () if mix.share < 0.02 => 0.0,
            () if mix.share > 0.98 => 1.0,
            () => mix.share,
        }
    };
    let mut rings: Vec<Vec<usize>> = vec![Vec::new(); usize::from(band)];
    for (i, d) in depth.iter().enumerate().filter(|(_, d)| **d > 0) {
        rings[usize::from(*d) - 1].push(i);
    }
    let mut out: Vec<f32> = (0..on.len()).map(whole).collect();
    // From the outermost pixels of the object outwards there is less and less
    // of it, and inwards more and more. So behind a pixel that is all or
    // nothing there is no need to look.
    for (n, ring) in rings.into_iter().enumerate() {
        let found: Vec<(usize, f32)> = ring
            .into_par_iter()
            .filter_map(|i| {
                let limit = match n {
                    0 => 1.0 - whole(i),
                    _ => before(&out, on, &depth, size, i),
                };
                (limit != whole(i)).then(|| match on[i] {
                    true => (i, share(i).max(limit)),
                    false => (i, share(i).min(limit)),
                })
            })
            .collect();
        found.into_iter().for_each(|(i, v)| out[i] = v);
    }
    out
}

/// The least, or outside the most, that the pixels one step nearer to the edge
/// have next to pixel `i`.
fn before(out: &[f32], on: &[bool], depth: &[u8], (w, h): (usize, usize), i: usize) -> f32 {
    let (x, y) = (i % w, i / w);
    let nearer = (y.saturating_sub(1)..(y + 2).min(h))
        .flat_map(|v| (x.saturating_sub(1)..(x + 2).min(w)).map(move |u| v * w + u))
        .filter(|&n| depth[n] + 1 == depth[i] && on[n] == on[i])
        .map(|n| out[n]);
    match on[i] {
        true => nearer.fold(1.0, f32::min),
        false => nearer.fold(0.0, f32::max),
    }
}

/// Every step of a mask made half as steep, as anti-aliasing does.
pub(crate) fn smoothed(on: &[bool], (w, h): (usize, usize), i: usize) -> f32 {
    let (x, y) = (i % w, i / w);
    let mut sum = 0.0;
    for (v, tall) in [
        (y.saturating_sub(1), 1.0),
        (y, 2.0),
        ((y + 1).min(h - 1), 1.0),
    ] {
        for (u, wide) in [
            (x.saturating_sub(1), 1.0),
            (x, 2.0),
            ((x + 1).min(w - 1), 1.0),
        ] {
            sum += f32::from(u8::from(on[v * w + u])) * tall * wide;
        }
    }
    sum / 16.0
}
