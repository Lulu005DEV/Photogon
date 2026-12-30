//! The blur of the filters for whole pixels: four numbers at once, which takes
//! a third of the time of one after the other.

use rayon::prelude::*;

use super::blur::{MEANS, mean_width};
use crate::depth::Px;

/// `blur::four_means` for pixels.
pub(super) fn four_means4(data: &[Px], width: usize, height: usize, sigma: f32) -> Vec<Px> {
    let wide = mean_width(sigma);
    let more = MEANS * (wide / 2.0).ceil() as usize;
    let pass = |line: &[Px], out: &mut [Px]| {
        let mut from = vec![line[0]; more];
        from.extend_from_slice(line);
        from.resize(line.len() + 2 * more, line[line.len() - 1]);
        let mut to = from.clone();
        for _ in 0..MEANS {
            running_mean4(&from, &mut to, wide);
            std::mem::swap(&mut from, &mut to);
        }
        out.copy_from_slice(&from[more..more + line.len()]);
    };
    // Along the rows, and turned; then along the columns, and back.
    let turned = turned4(data, width, height, pass);
    turned4(&turned, height, width, pass)
}

/// The rows of `data` after `pass`, as columns.
fn turned4(
    data: &[Px],
    width: usize,
    height: usize,
    pass: impl Fn(&[Px], &mut [Px]) + Sync,
) -> Vec<Px> {
    let mut rows = vec![[0.0; 4]; data.len()];
    let lines = rows.par_chunks_mut(width).zip(data.par_chunks(width));
    lines.for_each(|(out, line)| pass(line, out));
    let mut out = vec![[0.0; 4]; data.len()];
    const COLUMNS: usize = 8;
    let parts = out.par_chunks_mut(height * COLUMNS).enumerate();
    parts.for_each(|(i, columns)| {
        let first = i * COLUMNS;
        for (y, row) in rows.chunks_exact(width).enumerate() {
            for (c, column) in columns.chunks_exact_mut(height).enumerate() {
                column[y] = row[first + c];
            }
        }
    });
    out
}

/// `running_mean` for four numbers at once.
pub(super) fn running_mean4(row: &[Px], out: &mut [Px], wide: f32) {
    let (Some(&first), Some(&last)) = (row.first(), row.last()) else {
        return;
    };
    let half = f64::from(wide.max(1.0) - 1.0) / 2.0;
    let r = half.floor() as usize;
    let part = half - half.floor();
    let by = 1.0 / (2.0 * half + 1.0);
    let long = |p: Px| p.map(f64::from);
    let mut ends = vec![long(first); r + 1];
    ends.extend(row.iter().map(|p| long(*p)));
    ends.resize(row.len() + 2 * r + 2, long(last));
    let mut sum = [0.0f64; 4];
    for p in &ends[1..2 * r + 2] {
        (0..4).for_each(|c| sum[c] += p[c]);
    }
    let round = ends.iter().zip(&ends[1..]).zip(&ends[2 * r + 2..]);
    for (slot, ((before, gone), after)) in out.iter_mut().zip(round) {
        *slot = std::array::from_fn(|c| ((sum[c] + part * (before[c] + after[c])) * by) as f32);
        (0..4).for_each(|c| sum[c] += after[c] - gone[c]);
    }
}
