//! How Photoshop softens an effect: two averages of `size` pixels, one after
//! the other, along each axis. A straight edge fades out like the side of a
//! tent. (Found by the PhotoCraft project, see NOTICE.md, and checked on files
//! made in Photoshop.)

use rayon::prelude::*;

/// An average of so many pixels, which may be a fraction.
struct Mean {
    /// Pixels to each side that count at least in part.
    side: usize,
    /// How much the outermost ones count.
    last: f64,
    size: f64,
}

impl Mean {
    fn new(size: f32) -> Self {
        let size = f64::from(size.max(1.0));
        let side = (size / 2.0 - 0.5).ceil().max(0.0);
        Self {
            side: side as usize,
            last: size / 2.0 - (side - 0.5),
            size,
        }
    }

    /// The averages round every pixel of `from`, which has nothing beyond its
    /// ends. `out` starts `before` pixels ahead of it.
    fn along(&self, from: &[f64], before: usize, out: &mut [f64]) {
        let side = self.side;
        // A running sum, so that the size costs nothing.
        let mut sums = Vec::with_capacity(from.len() + 1);
        let mut sum = 0.0;
        sums.push(0.0);
        for v in from {
            sum += v;
            sums.push(sum);
        }
        let upto = |i: i64| sums[i.clamp(0, from.len() as i64) as usize];
        let at = |i: i64| usize::try_from(i).ok().and_then(|i| from.get(i));
        for (k, o) in out.iter_mut().enumerate() {
            let x = k as i64 - before as i64;
            let reach = side as i64;
            let whole = upto(x + reach) - upto(x - reach + 1);
            let ends = at(x - reach).unwrap_or(&0.0) + at(x + reach).unwrap_or(&0.0);
            *o = (whole + ends * self.last) / self.size;
        }
    }

    /// Both averages along one line.
    fn twice(&self, line: &mut [f32]) {
        if line.iter().all(|v| *v == line[0]) && line[0] == 0.0 {
            return;
        }
        let from: Vec<f64> = line.iter().map(|v| f64::from(*v)).collect();
        let mut once = vec![0.0; from.len() + 2 * self.side];
        self.along(&from, self.side, &mut once);
        let mut out = vec![0.0; once.len()];
        self.along(&once, 0, &mut out);
        for (v, o) in line.iter_mut().zip(&out[self.side..]) {
            *v = *o as f32;
        }
    }
}

fn turned(field: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0.0; field.len()];
    out.par_chunks_mut(h).enumerate().for_each(|(x, column)| {
        for (y, v) in column.iter_mut().enumerate() {
            *v = field[y * w + x];
        }
    });
    out
}

/// Softens a field `w` by `h` pixels large, with nothing around it.
pub(super) fn tent(field: &mut Vec<f32>, w: usize, h: usize, size: f32) {
    let mean = Mean::new(size);
    if mean.side == 0 || field.is_empty() {
        return;
    }
    field.par_chunks_mut(w).for_each(|row| mean.twice(row));
    let mut across = turned(field, w, h);
    across.par_chunks_mut(h).for_each(|row| mean.twice(row));
    *field = turned(&across, h, w);
}

/// The same for the smallest size, 1, which spreads over a pixel each way.
pub(super) fn tent_of_one(field: &mut Vec<f32>, w: usize, h: usize) {
    let row = |line: &mut [f32]| {
        let from = line.to_vec();
        let at = |i: usize| from.get(i).copied().unwrap_or(0.0);
        for (i, v) in line.iter_mut().enumerate() {
            let before = i.checked_sub(1).map_or(0.0, at);
            *v = before / 4.0 + at(i) / 2.0 + at(i + 1) / 4.0;
        }
    };
    if field.is_empty() {
        return;
    }
    field.par_chunks_mut(w).for_each(row);
    let mut across = turned(field, w, h);
    across.par_chunks_mut(h).for_each(row);
    *field = turned(&across, h, w);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(size: f32) -> Vec<f32> {
        let mut field = vec![0.0; 21 * 21];
        field[10 * 21 + 10] = 1.0;
        tent(&mut field, 21, 21, size);
        field
    }

    #[test]
    fn a_point_becomes_a_tent() {
        let got = point(4.0);
        // Along the axis: 1, 4, 8, 12, 14, 12, 8, 4, 1 of 64.
        let steps = [14.0, 12.0, 8.0, 4.0, 1.0, 0.0].map(|v| v / 64.0 * 14.0 / 64.0);
        for (i, want) in steps.into_iter().enumerate() {
            for at in [10 * 21 + 10 + i, 10 * 21 + 10 - i, (10 + i) * 21 + 10] {
                assert!((got[at] - want).abs() < 1e-6, "{i}: {} {want}", got[at]);
            }
        }
        for size in [1.5, 2.0, 3.0, 5.7, 8.0] {
            let sum: f32 = point(size).iter().sum();
            assert!((sum - 1.0).abs() < 1e-4, "{size}: {sum}");
        }
    }

    #[test]
    fn the_smallest_reaches_one_pixel() {
        let mut edge = vec![0.0, 0.0, 1.0, 1.0, 1.0];
        tent_of_one(&mut edge, 5, 1);
        assert_eq!(
            edge.iter().map(|v| v * 8.0).collect::<Vec<_>>()[..3],
            [0.0, 1.0, 3.0]
        );
    }
}
