//! Making a picture smaller and larger, for filling holes.

use rayon::prelude::*;

use super::grid::P;

/// For each new place, the old places it takes from and how much of each: a
/// tent as wide as the step.
fn shares(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let step = from as f32 / to as f32;
    let wide = step.max(1.0);
    let share = |i: usize| {
        let middle = (i as f32 + 0.5) * step;
        let first = (middle - wide).floor().max(0.0) as usize;
        let last = ((middle + wide).ceil() as usize).min(from);
        let all: Vec<f32> = (first..last)
            .map(|j| (1.0 - (j as f32 + 0.5 - middle).abs() / wide).max(0.0))
            .collect();
        let sum: f32 = all.iter().sum::<f32>().max(1e-6);
        (first, all.iter().map(|v| v / sum).collect())
    };
    (0..to).map(share).collect()
}

fn resized(data: &[P], (w, h): (usize, usize), (nw, nh): (usize, usize)) -> Vec<P> {
    if (w, h) == (nw, nh) {
        return data.to_vec();
    }
    let add = |sum: &mut P, p: &P, share: f32| (0..4).for_each(|k| sum[k] += p[k] * share);
    let across = shares(w, nw);
    let mut wide = vec![[0.0; 4]; nw * h];
    wide.par_chunks_mut(nw)
        .zip(data.par_chunks(w))
        .for_each(|(out, row)| {
            for (o, (first, all)) in out.iter_mut().zip(&across) {
                all.iter()
                    .zip(&row[*first..])
                    .for_each(|(s, p)| add(o, p, *s));
            }
        });
    let down = shares(h, nh);
    let mut out = vec![[0.0; 4]; nw * nh];
    out.par_chunks_mut(nw)
        .zip(&down)
        .for_each(|(out, (first, all))| {
            for (row, share) in wide[first * nw..].chunks(nw).zip(all) {
                out.iter_mut().zip(row).for_each(|(o, p)| add(o, p, *share));
            }
        });
    out
}

/// Each pixel is the average of the ones it stands for.
pub(super) fn reduced(data: &[P], from: (usize, usize), to: (usize, usize)) -> Vec<P> {
    resized(data, from, to)
}

/// Smoothly larger.
pub(super) fn enlarged(data: &[P], from: (usize, usize), to: (usize, usize)) -> Vec<P> {
    resized(data, from, to)
}
