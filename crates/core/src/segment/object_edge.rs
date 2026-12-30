//! From a rough map of an object, as a model gives it on a coarse grid, to a
//! selection that ends exactly where the object does.

use rayon::prelude::*;

use super::exact::{exact_edge, smoothed};
use super::guided::guided_filter;
use super::image::Image;
use super::known::Known;
use super::pieces::{only_joined, without_specks};
use super::rim::depths;
use super::settle::settled;

/// How much the rough map counts beside the colors.
const TRUST: f32 = 0.3;
/// How much the colors count beside the visible edges.
const COLORS: f32 = 0.8;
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
    let known = Known::of(&image.px, image.w, &on, &depth, band);
    let radius = usize::from(band).clamp(2, 40);
    let laid = guided_filter(image, map, radius, 1e-4);
    let judged = |i: usize| {
        if depth[i] == 0 {
            return f32::from(u8::from(on[i]));
        }
        let at = (i % image.w, i / image.w);
        let Some(told) = known.tell(&image.px[i], at) else {
            return laid[i];
        };
        let seen = laid[i] + (told - laid[i]) * COLORS;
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
    let judged = settled(&image.px, size, judged, |i| depth[i] > 0);
    let mut fine: Vec<bool> = judged.iter().map(|v| *v > 0.5).collect();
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
