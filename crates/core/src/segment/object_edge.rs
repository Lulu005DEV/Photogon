//! From a rough map of an object, as a model gives it on a coarse grid, to a
//! selection that ends exactly where the object does.

use rayon::prelude::*;

use super::exact::{exact_edge, smoothed};
use super::guided::guided_filter;
use super::image::Image;
use super::pieces::{only_joined, without_specks};
use super::rim::{depths, mix};

/// The colors on both sides of the edge, on a grid of its own.
struct Grid {
    step: usize,
    w: usize,
    h: usize,
    /// For the outside and the inside: the color and how much of it there is.
    cells: [Vec<([f32; 3], f32)>; 2],
}

impl Grid {
    fn of(image: &Image, on: &[bool], depth: &[u8], band: u8) -> Self {
        let step = usize::from(band / 4).max(1);
        let (w, h) = (image.w.div_ceil(step), image.h.div_ceil(step));
        let mut cells = [vec![([0.0; 3], 0.0); w * h], vec![([0.0; 3], 0.0); w * h]];
        for (i, px) in image.px.iter().enumerate() {
            // The deeper a pixel, the surer its side.
            let sure = match depth[i] {
                0 => 1.0,
                d => (f32::from(d) / f32::from(band + 1)).powi(4),
            };
            let cell = &mut cells[usize::from(on[i])][i / image.w / step * w + i % image.w / step];
            (0..3).for_each(|c| cell.0[c] += px[c] * sure);
            cell.1 += sure;
        }
        Self { step, w, h, cells }
    }

    /// The mean colors inside and outside near a pixel.
    fn near(&self, x: usize, y: usize, reach: usize) -> Option<([f32; 3], [f32; 3])> {
        let (x, y) = (x / self.step, y / self.step);
        let (mut sum, mut all) = ([[0.0f32; 3]; 2], [0.0f32; 2]);
        for v in y.saturating_sub(reach)..(y + reach + 1).min(self.h) {
            for u in x.saturating_sub(reach)..(x + reach + 1).min(self.w) {
                let near = 1.0 / (1.0 + (u.abs_diff(x).pow(2) + v.abs_diff(y).pow(2)) as f32);
                for side in 0..2 {
                    let (color, much) = self.cells[side][v * self.w + u];
                    (0..3).for_each(|c| sum[side][c] += color[c] * near);
                    all[side] += much * near;
                }
            }
        }
        let mean = |side: usize| sum[side].map(|v| v / all[side]);
        (all[0] > 1e-4 && all[1] > 1e-4).then(|| (mean(1), mean(0)))
    }
}

fn smoothstep(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much the rough map counts beside the colors.
const TRUST: f32 = 0.3;
/// The widest edge that is looked at, in steps to either side.
const WIDEST: u8 = 8;

/// How far from the edge the pixels are mixed from both sides: 3 steps for a
/// crisp edge, and more for one out of focus.
fn softness(image: &Image, on: &[bool], size: (usize, usize)) -> u8 {
    let px = |i: usize| image.px[i];
    let wide = exact_edge(px, on, size, WIDEST, |i| f32::from(u8::from(on[i])));
    let mixed = wide.iter().filter(|v| (0.12..0.88).contains(*v)).count();
    let rim = depths(on, size, 1).iter().filter(|d| **d == 1).count();
    // The rim has a pixel on either side.
    let across = 2.0 * mixed as f32 / rim.max(1) as f32;
    (across.ceil() as u8 + 1).clamp(3, WIDEST)
}

/// The object that `map` (0 to 1) shows, with its exact edge. The map was made
/// on cells of `cell` pixels and may be wrong by about as much.
pub fn exact_object(image: &Image, map: &[f32], cell: f32) -> Vec<f32> {
    let size = (image.w, image.h);
    let on: Vec<bool> = map.iter().map(|v| *v > 0.5).collect();
    let band = ((cell * 1.5).ceil() as u8).clamp(1, 60) + 2;
    let depth = depths(&on, size, band);
    let grid = Grid::of(image, &on, &depth, band);
    let reach = usize::from(band) * 2 / grid.step + 1;
    let radius = usize::from(band).clamp(2, 40);
    let laid = guided_filter(image, map, radius, 1e-4);
    let judged = |i: usize| {
        if depth[i] == 0 {
            return f32::from(u8::from(on[i]));
        }
        let Some((front, back)) = grid.near(i % image.w, i / image.w, reach) else {
            return laid[i];
        };
        let mix = mix(&image.px[i], &front, &back);
        // Sides of one color say little about the pixel, and neither do they
        // if it is like none of them.
        let told = smoothstep(0.004, 0.03, mix.apart) * (1.0 - smoothstep(0.02, 0.12, mix.off));
        let seen = laid[i] + (mix.share - laid[i]) * told;
        // The farther from the rough edge, the less likely it is wrong.
        let away = f32::from(depth[i]) / f32::from(band + 1);
        let rough = if on[i] {
            0.5 + away / 2.0
        } else {
            0.5 - away / 2.0
        };
        seen + (rough - seen) * TRUST
    };
    let judged: Vec<f32> = (0..on.len()).into_par_iter().map(judged).collect();
    let calm = |i: usize| match depth[i] {
        0 => on[i],
        _ => mean_around(&judged, size, i) > 0.5,
    };
    let mut fine: Vec<bool> = (0..on.len()).into_par_iter().map(calm).collect();
    only_joined(&mut fine, &on, &depth, size);
    // The map has nothing to say about things as small as two of its cells.
    without_specks(
        &mut fine,
        size,
        (cell * 2.0 + 2.0).max(4.0).powi(2) as usize,
    );
    let band = softness(image, &fine, size);
    exact_edge(
        |i| image.px[i],
        &fine,
        size,
        band,
        |i| smoothed(&fine, size, i),
    )
}

fn mean_around(v: &[f32], (w, h): (usize, usize), i: usize) -> f32 {
    let (x, y) = (i % w, i / w);
    let (mut sum, mut n) = (0.0, 0.0);
    for b in y.saturating_sub(1)..(y + 2).min(h) {
        for a in x.saturating_sub(1)..(x + 2).min(w) {
            sum += v[b * w + a];
            n += 1.0;
        }
    }
    sum / n
}
