//! Select Subject: a guess at the main object from how much it stands out
//! from the sides of the picture (see `salient`), cut out along its edges.
//! No trained model: it does not know what things are.

use super::cutout::{WORK_SIDE, finish};
use super::grabcut::{GrabCut, Hint, grabcut_led};
use super::image::Image;
use super::salient::salience;

/// Otsu threshold of values in `0..=max`.
fn otsu(values: &[f32], max: f32) -> f32 {
    let mut bins = [0u32; 64];
    for v in values {
        bins[((v / max).clamp(0.0, 0.999) * 64.0) as usize] += 1;
    }
    let total: f32 = values.len() as f32;
    let sum: f32 = bins
        .iter()
        .enumerate()
        .map(|(i, &n)| i as f32 * n as f32)
        .sum();
    let (mut below, mut weight, mut best) = (0.0f32, 0.0f32, (0.0f32, 32));
    for (i, &n) in bins.iter().enumerate() {
        weight += n as f32;
        below += i as f32 * n as f32;
        if weight == 0.0 || weight == total {
            continue;
        }
        let (m0, m1) = (below / weight, (sum - below) / (total - weight));
        let between = weight * (total - weight) * (m0 - m1).powi(2);
        if between > best.0 {
            best = (between, i);
        }
    }
    (best.1 as f32 + 1.0) / 64.0 * max
}

/// The largest 4-connected group of true cells.
fn largest(mask: &[bool], w: usize, h: usize) -> Vec<bool> {
    let mut label = vec![0u32; w * h];
    let (mut best, mut best_size, mut next) = (0u32, 0usize, 0u32);
    for start in 0..w * h {
        if !mask[start] || label[start] != 0 {
            continue;
        }
        next += 1;
        let mut stack = vec![start];
        label[start] = next;
        let mut size = 0;
        while let Some(i) = stack.pop() {
            size += 1;
            let (x, y) = (i % w, i / w);
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (y > 0).then(|| i - w),
                (y + 1 < h).then(|| i + w),
            ];
            for j in near.into_iter().flatten() {
                if mask[j] && label[j] == 0 {
                    label[j] = next;
                    stack.push(j);
                }
            }
        }
        if size > best_size {
            (best, best_size) = (next, size);
        }
    }
    label.iter().map(|&l| l == best && best != 0).collect()
}

/// The pixels of a band along each side of the picture.
fn sides(w: usize, h: usize) -> [Vec<usize>; 4] {
    let band = (w.min(h) / 30).max(1);
    let all = |keep: &dyn Fn(usize, usize) -> bool| -> Vec<usize> {
        (0..w * h).filter(|&i| keep(i % w, i / w)).collect()
    };
    [
        all(&|_, y| y < band),
        all(&|_, y| y >= h - band),
        all(&|x, _| x < band),
        all(&|x, _| x >= w - band),
    ]
}

/// The object that `map` (0 to 1) hints at, cut out along the colours'
/// edges. Pixels in `never` stay out of it.
pub(super) fn cut_by(image: &Image, map: &[f32], never: Option<&[bool]>) -> Vec<bool> {
    let limit = otsu(map, 1.0);
    let above: Vec<f32> = map.iter().copied().filter(|&v| v > limit).collect();
    let sure = above.iter().sum::<f32>() / above.len().max(1) as f32;
    let barred = |i: usize| never.is_some_and(|n| n[i]);
    let hints: Vec<Hint> = (0..map.len())
        .map(|i| match map[i] {
            _ if barred(i) => Hint::Background,
            v if v > sure => Hint::Object,
            v if v < limit * 0.4 => Hint::Background,
            _ => Hint::Maybe,
        })
        .collect();
    let cut = grabcut_led(image, &hints, (map, limit), GrabCut::default());
    largest(&cut, image.w, image.h)
}

/// A soft mask over the image for the main subject, or `None` if nothing
/// stands out.
pub fn find_subject(image: &Image) -> Option<Vec<f32>> {
    let (small, factor) = image.reduced(WORK_SIDE);
    let (w, h) = (small.w, small.h);
    if w < 8 || h < 8 {
        return None;
    }
    let (wide, high) = (w as f32, h as f32);
    let map = salience(
        &small,
        &sides(w, h),
        (wide / 2.0, high / 2.0),
        (wide * 0.38, high * 0.38),
    )?;
    let cut = cut_by(&small, &map, None);
    let area = cut.iter().filter(|&&c| c).count();
    (area * 100 >= w * h && area * 100 <= w * h * 95).then(|| finish(image, &cut, w, h, factor))
}
