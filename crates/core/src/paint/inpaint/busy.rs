//! How busy the picture is around each pixel, across and down. Without it the
//! best match of a blur is another blur, and a hole in grass or fur ends up
//! smooth (the idea is from Newson and others, "Video Inpainting of Complex
//! Scenes", 2014).

use rayon::prelude::*;

use super::grid::{Grid, P};
use crate::filter::blur::box_blur;

pub(super) type Busy = [f32; 2];

/// How much a difference in busyness counts beside one in color, squared.
pub(super) const WEIGHT: f32 = 150.0;
/// How far around a pixel is looked, in pixels of the picture.
const REACH: usize = 7;

fn step(a: P, b: P) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f32>() / 3.0
}

/// How busy each known pixel's surroundings are. In the hole it is nothing yet.
pub(super) fn of(g: &Grid) -> Vec<Busy> {
    let (w, h) = (g.w, g.h);
    let known = |i: usize| !g.hole[i];
    // The steps to the right and down between two known pixels, and how many.
    let one = |by: usize, last: &(dyn Fn(usize) -> bool + Sync)| -> (Vec<f32>, Vec<f32>) {
        let each = (0..w * h).into_par_iter().map(|i| {
            if last(i) || !known(i) || !known(i + by) {
                return (0.0, 0.0);
            }
            (step(g.px[i], g.px[i + by]), 1.0)
        });
        let (mut sum, mut count): (Vec<f32>, Vec<f32>) = each.unzip();
        box_blur(&mut sum, w, h, REACH);
        box_blur(&mut count, w, h, REACH);
        (sum, count)
    };
    let (across, a) = one(1, &|i| i % w + 1 == w);
    let (down, d) = one(w, &|i| i + w >= w * h);
    let mean = |sum: f32, n: f32| if n > 1e-4 { sum / n } else { 0.0 };
    (0..w * h)
        .map(|i| match known(i) {
            true => [mean(across[i], a[i]), mean(down[i], d[i])],
            false => [0.0; 2],
        })
        .collect()
}
