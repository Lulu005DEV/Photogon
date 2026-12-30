//! Separable blurs on single-channel buffers.

use rayon::prelude::*;

/// Above this, a true Gaussian kernel is replaced by three box blurs.
const EXACT_LIMIT: f32 = 4.0;

/// Gaussian blur in place; edge pixels are repeated outwards. Photoshop's mask
/// feathers have just this; its filters are `four_means`.
pub fn gaussian(data: &mut [f32], width: usize, height: usize, sigma: f32) {
    if sigma <= 0.0 || width == 0 || height == 0 {
        return;
    }
    if sigma <= EXACT_LIMIT {
        let kernel = kernel(sigma);
        both_axes(data, width, height, |row, out| convolve(row, out, &kernel));
    } else {
        // All three along the rows and then down the columns, so that the
        // picture is turned only once each way.
        let [first, second, third] = box_widths(sigma);
        both_axes(data, width, height, |row, out| {
            running_mean(row, out, first);
            let half = out.to_vec();
            let mut rest = vec![0.0; half.len()];
            running_mean(&half, &mut rest, second);
            running_mean(&rest, out, third);
        });
    }
}

/// From this radius on, four means in a row stand in for a Gaussian, as in
/// Photoshop. The steps of its blurs show it, and its results are less than one
/// step of 255 away at every radius in the reference files (1.5, 3, 4, 5, 20).
pub(super) const MEANS_FROM: f32 = 1.5;
pub(super) const MEANS: usize = 4;

/// The Gaussian blur of the filters, in place; edge pixels are repeated
/// outwards.
pub fn four_means(data: &mut [f32], width: usize, height: usize, sigma: f32) {
    if sigma <= 0.0 || width == 0 || height == 0 {
        return;
    }
    if sigma < MEANS_FROM {
        // The four means of the smallest of those are a little wider.
        let kernel = kernel(sigma * (1.0 + 0.08 * (sigma - 1.0).max(0.0)));
        both_axes(data, width, height, |row, out| convolve(row, out, &kernel));
        return;
    }
    let wide = mean_width(sigma);
    // The edges go on far enough for all the means together.
    let more = MEANS * (wide / 2.0).ceil() as usize;
    // All along the rows and then down the columns, so that the picture is
    // turned only once each way.
    both_axes(data, width, height, |row, out| {
        let (Some(&first), Some(&last)) = (row.first(), row.last()) else {
            return;
        };
        let mut from = vec![first; more + row.len()];
        from[more..].copy_from_slice(row);
        from.resize(row.len() + 2 * more, last);
        let mut to = from.clone();
        for _ in 0..MEANS {
            running_mean(&from, &mut to, wide);
            std::mem::swap(&mut from, &mut to);
        }
        out.copy_from_slice(&from[more..more + row.len()]);
    });
}

/// How wide each of the means is. Four of a width `w` together spread like a
/// Gaussian of `sigma` if `w * w = 3 * sigma * sigma + 1`; Photoshop's are a
/// little narrower.
pub(super) fn mean_width(sigma: f32) -> f32 {
    ((3.0 * sigma * sigma + 1.0).sqrt() - 0.15).max(1.0)
}

/// A Gaussian cut off at `reach` pixels, so nothing spreads further.
pub fn gaussian_within(data: &mut [f32], width: usize, height: usize, sigma: f32, reach: f32) {
    if sigma <= 1e-3 || width == 0 || height == 0 {
        return;
    }
    let reach = (reach.round() as i32).max(1);
    let mut kernel: Vec<f32> = (-reach..=reach)
        .map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp())
        .collect();
    let total: f32 = kernel.iter().sum();
    kernel.iter_mut().for_each(|w| *w /= total);
    both_axes(data, width, height, |row, out| convolve(row, out, &kernel));
}

/// A square mean filter of side `2 * radius + 1`.
pub fn box_blur(data: &mut [f32], width: usize, height: usize, radius: usize) {
    if radius > 0 && width > 0 && height > 0 {
        both_axes(data, width, height, |row, out| {
            running_mean(row, out, (2 * radius + 1) as f32)
        });
    }
}

fn kernel(sigma: f32) -> Vec<f32> {
    let reach = (sigma * 3.0).ceil() as i32;
    let mut weights: Vec<f32> = (-reach..=reach)
        .map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp())
        .collect();
    let total: f32 = weights.iter().sum();
    weights.iter_mut().for_each(|w| *w /= total);
    weights
}

/// Widths of three box blurs that together approximate a Gaussian.
fn box_widths(sigma: f32) -> [f32; 3] {
    let n = 3.0;
    let mut low = (12.0 * sigma * sigma / n + 1.0).sqrt().floor();
    if low % 2.0 == 0.0 {
        low -= 1.0;
    }
    let count =
        (12.0 * sigma * sigma - n * low * low - 4.0 * n * low - 3.0 * n) / (-4.0 * low - 4.0);
    let count = count.round().max(0.0) as usize;
    let radius = ((low - 1.0) / 2.0).max(0.0) as usize;
    let wide = |radius: usize| (2 * radius + 1) as f32;
    std::array::from_fn(|i| wide(if i < count { radius } else { radius + 1 }))
}

/// Pixels of a row worked on together, so that they stay near the processor.
const STRETCH: usize = 1024;

/// `kernel` is the same on both sides of its middle.
fn convolve(row: &[f32], out: &mut [f32], kernel: &[f32]) {
    let (Some(&first), Some(&last)) = (row.first(), row.last()) else {
        return;
    };
    let reach = kernel.len() / 2;
    let mut wide = vec![first; row.len() + 2 * reach];
    wide[reach..reach + row.len()].copy_from_slice(row);
    wide[reach + row.len()..].fill(last);
    for (i, out) in out.chunks_mut(STRETCH).enumerate() {
        let (from, n) = (i * STRETCH + reach, out.len());
        let middle = kernel[reach];
        for (o, v) in out.iter_mut().zip(&wide[from..from + n]) {
            *o = v * middle;
        }
        for k in 1..=reach {
            let weight = kernel[reach + k];
            let (left, right) = (&wide[from - k..][..n], &wide[from + k..][..n]);
            for ((o, l), r) in out.iter_mut().zip(left).zip(right) {
                *o += (l + r) * weight;
            }
        }
    }
}

/// The mean of `wide` pixels around each; the outermost two count in part if
/// that is not an odd number.
fn running_mean(row: &[f32], out: &mut [f32], wide: f32) {
    let last = row.len() as isize - 1;
    let at = |i: isize| f64::from(row[i.clamp(0, last) as usize]);
    let half = f64::from(wide.max(1.0) - 1.0) / 2.0;
    let r = half.floor() as isize;
    let part = half - half.floor();
    let mut sum: f64 = (-r..=r).map(at).sum();
    for (x, slot) in out.iter_mut().enumerate() {
        let x = x as isize;
        let ends = if part > 0.0 {
            part * (at(x - r - 1) + at(x + r + 1))
        } else {
            0.0
        };
        *slot = ((sum + ends) / (2.0 * half + 1.0)) as f32;
        sum += at(x + r + 1) - at(x - r);
    }
}

fn rows(data: &mut [f32], width: usize, pass: &(impl Fn(&[f32], &mut [f32]) + Sync)) {
    data.par_chunks_mut(width).for_each(|row| {
        let input = row.to_vec();
        pass(&input, row);
    });
}

/// Runs a row filter along rows, then along columns.
fn both_axes(data: &mut [f32], w: usize, h: usize, pass: impl Fn(&[f32], &mut [f32]) + Sync) {
    rows(data, w, &pass);
    let mut turned = transpose(data, w, h);
    rows(&mut turned, h, &pass);
    data.copy_from_slice(&transpose(&turned, h, w));
}

/// Columns turned together, so that each stretch of memory is read once.
const TOGETHER: usize = 32;

fn transpose(data: &[f32], width: usize, height: usize) -> Vec<f32> {
    let mut out = vec![0.0; data.len()];
    out.par_chunks_mut(height * TOGETHER)
        .enumerate()
        .for_each(|(i, columns)| {
            let first = i * TOGETHER;
            let count = columns.len() / height;
            for (y, row) in data.chunks_exact(width).enumerate() {
                for (c, v) in row[first..first + count].iter().enumerate() {
                    columns[c * height + y] = *v;
                }
            }
        });
    out
}
