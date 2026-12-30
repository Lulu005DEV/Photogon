//! The edge of the sky mask: filling the gaps that Select Sky leaves beside
//! thin objects, moving the edge and softening it.

use super::image::Image;
use crate::filter::distance::distance_to;

/// How far from the found sky, in pixels, a gap is still looked for.
fn reach_for(w: usize, h: usize) -> f32 {
    (w.max(h) as f32 * 0.012).max(6.0)
}

/// How far a colour may be from the sky's colour on its row and still count.
const TOLERANCE: f32 = 0.1;

/// The average sky colour on each row of the found sky, with rows that have
/// too little taking the nearest row that has enough. `None` if there is no sky at all.
fn row_colours(mask: &[f32], image: &Image) -> Option<Vec<[f32; 3]>> {
    // A few stray pixels do not make a row of sky.
    let enough = (image.w as f32 / 10.0).max(3.0);
    let sums: Vec<Option<[f32; 3]>> = (0..image.h)
        .map(|y| {
            let row = (0..image.w).filter(|&x| mask[y * image.w + x] >= 0.5);
            let (n, sum) = row.fold((0.0, [0.0; 3]), |(n, s), x| {
                let p = image.at(x, y);
                (n + 1.0, [s[0] + p[0], s[1] + p[1], s[2] + p[2]])
            });
            (n >= enough).then(|| sum.map(|c| c / n))
        })
        .collect();
    let near = |y: usize| {
        (0..image.h)
            .map(|d| [y.checked_sub(d), Some(y + d)])
            .find_map(|c| {
                c.into_iter()
                    .flatten()
                    .find_map(|r| sums.get(r).copied().flatten())
            })
    };
    (0..image.h).map(near).collect()
}

/// Adds the sky-coloured pixels that are close to an object and join the
/// sky through pixels like them. Only the thin parts count, which are the halo
/// along an object's edge and the gaps between objects: the middle of a large
/// area that happens to be the colour of the sky is left alone.
pub(super) fn fill_by_colour(mask: &mut [f32], image: &Image) {
    let (w, h) = (image.w, image.h);
    let Some(rows) = row_colours(mask, image) else {
        return;
    };
    let inside: Vec<bool> = mask.iter().map(|&m| m >= 0.5).collect();
    let like = |i: usize| {
        let (p, q) = (image.px[i], rows[i / w]);
        let d: f32 = (0..3).map(|c| (p[c] - q[c]).powi(2)).sum();
        d.sqrt() < TOLERANCE
    };
    let object: Vec<bool> = (0..w * h).map(|i| !inside[i] && !like(i)).collect();
    let thin = distance_to(&object, w, h);
    let reach = reach_for(w, h);
    let mut taken = inside.clone();
    let mut stack: Vec<usize> = (0..w * h).filter(|&i| inside[i]).collect();
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        let around = [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ];
        for j in around.into_iter().flatten() {
            if !taken[j] && thin[j] <= reach && like(j) {
                taken[j] = true;
                mask[j] = 1.0;
                stack.push(j);
            }
        }
    }
}

pub(super) fn move_edge(mask: &[f32], w: usize, h: usize, by: f32) -> Vec<f32> {
    let inside: Vec<bool> = mask.iter().map(|&v| v >= 0.5).collect();
    let (target, grow) = if by > 0.0 {
        (inside, true)
    } else {
        (inside.iter().map(|&b| !b).collect(), false)
    };
    let away = distance_to(&target, w, h);
    away.iter()
        .zip(mask)
        .map(|(&d, &m)| match (d <= by.abs(), grow) {
            (true, true) => 1.0,
            (true, false) => 0.0,
            (false, _) => m,
        })
        .map(|v: f32| v.clamp(0.0, 1.0))
        .collect()
}

fn blur_line(line: &mut [f32], radius: usize) {
    let n = line.len();
    let src = line.to_vec();
    let at = |i: isize| src[i.clamp(0, n as isize - 1) as usize];
    let r = radius as isize;
    let mut sum: f32 = (-r..=r).map(at).sum();
    for i in 0..n as isize {
        line[i as usize] = sum / (2 * r + 1) as f32;
        sum += at(i + r + 1) - at(i - r);
    }
}

/// Two passes of a box blur in each direction: close to a Gaussian.
pub(super) fn soften(mask: &mut [f32], w: usize, h: usize, radius: f32) {
    let radius = (radius * 0.6).round() as usize;
    if radius == 0 || w == 0 || h == 0 {
        return;
    }
    for _ in 0..2 {
        mask.chunks_mut(w).for_each(|row| blur_line(row, radius));
        for x in 0..w {
            let mut column: Vec<f32> = (0..h).map(|y| mask[y * w + x]).collect();
            blur_line(&mut column, radius);
            column
                .iter()
                .enumerate()
                .for_each(|(y, &v)| mask[y * w + x] = v);
        }
    }
}
