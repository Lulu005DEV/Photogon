//! Quick Selection: how much of the region a stroke could spread to is the
//! thing under it. Color alone runs on into everything that looks alike, so
//! this looks for the shortest line along strong edges around the stroke,
//! and trusts what lies far from it less and less.

use std::collections::VecDeque;

use super::banded_cut::Field;
use super::color_model::Model;
use super::image::Image;
use crate::geom::{IRect, beside};

/// Within this many radii of the stroke distance does not count, and past
/// `FAR` times that nothing is looked at. Distance is that of a walk: over
/// even ground it is short, and over edges and texture long.
const NEAR: f32 = 4.0;
const FAR: f32 = 4.5;
/// Past so many radii the region is no longer taken for the thing at first.
const FAR_OUT: f32 = 12.0;
/// What each `NEAR` more costs.
const SLOPE: f64 = 10.0;
/// What a pixel costs that the color did not reach.
const MISSED: f64 = 0.5;
/// How much what the brush touched leans towards the thing.
const TOUCHED: f64 = 6.0;
/// The colors of the thing and of the rest are learned from where the region
/// went, and then again from the first cut.
const ROUNDS: usize = 2;
const COLORS: (usize, usize) = (6, 8);
/// A step over even ground, and what a change of color adds to it.
const STEP: f32 = 0.12;
const CLIMB: f32 = 45.0;

/// How far each pixel is from those in `from`, walking.
fn walk(px: &[[f32; 3]], from: &[bool], w: usize, h: usize) -> Vec<f32> {
    let mut away: Vec<f32> = from.iter().map(|f| if *f { 0.0 } else { 1e9 }).collect();
    let step = |a: usize, b: usize, long: f32| {
        let d = |c: usize| (px[a][c] - px[b][c]).powi(2);
        long * (STEP + CLIMB * ((d(0) + d(1) + d(2)) / 3.0).sqrt()).min(long * 1.5)
    };
    let slant = std::f32::consts::SQRT_2;
    // There and back, twice: enough for the bends that matter.
    for turn in 0..4 {
        let back = turn % 2 == 1;
        for n in 0..w * h {
            let i = if back { w * h - 1 - n } else { n };
            let (x, y) = (i % w, i / w);
            let (x, y) = if back { (w - 1 - x, h - 1 - y) } else { (x, y) };
            // The neighbors that were seen before, as steps in the order.
            let near = [
                (x > 0).then_some((1, 1.0)),
                (y > 0).then_some((w, 1.0)),
                (x > 0 && y > 0).then_some((w + 1, slant)),
                (x + 1 < w && y > 0).then_some((w - 1, slant)),
            ];
            for (by, long) in near.into_iter().flatten() {
                let j = if back { i + by } else { i - by };
                away[i] = away[i].min(away[j] + step(i, j, long));
            }
        }
    }
    away
}

/// What of `reached`, the region the color of the stroke spreads to, belongs
/// to the thing under it. `seeds` is what the brush covered and `core` the
/// middle of that.
pub(super) fn under_stroke(
    image: &Image,
    (reached, seeds, core): (&[bool], &[bool], &[bool]),
    radius: f32,
) -> Vec<bool> {
    let all = walk(&image.px, seeds, image.w, image.h);
    let far = radius * NEAR * FAR;
    let looked = (0..all.len()).filter(|&i| all[i] <= far);
    let looked = looked.map(|i| IRect::new((i % image.w) as i32, (i / image.w) as i32, 1, 1));
    let Some(window) = looked.reduce(|a, b| a.union(b)) else {
        return reached.to_vec();
    };
    let (w, h) = (window.w as usize, window.h as usize);
    let place = |i: usize| {
        let (x, y) = (window.x as usize + i % w, window.y as usize + i / w);
        y * image.w + x
    };
    let px: Vec<[f32; 3]> = (0..w * h).map(|i| image.px[place(i)]).collect();
    let (mut inside, mut outside) = (Vec::new(), Vec::new());
    for at in (0..w * h).map(place) {
        if seeds[at] && reached[at] {
            inside.push(image.px[at]);
        } else if !seeds[at] && (!reached[at] || all[at] > radius * FAR_OUT) {
            outside.push(image.px[at]);
        }
    }
    let mut field = Field {
        w,
        h,
        px,
        costs: Vec::new(),
    };
    let mut side = Vec::new();
    for _ in 0..ROUNDS {
        if inside.is_empty() || outside.is_empty() {
            break;
        }
        let (object, rest) = (
            Model::fit(&inside, COLORS.0),
            Model::fit(&outside, COLORS.1),
        );
        let cost = |i: usize| {
            let at = place(i);
            if core[at] {
                return (1e9, 0.0);
            }
            let far = f64::from((all[at] / (radius * NEAR) - 1.0).max(0.0)) * SLOPE;
            let missed = if reached[at] { 0.0 } else { MISSED };
            let touched = if seeds[at] { TOUCHED } else { 0.0 };
            let (a, b) = (
                rest.cost(image.px[at]) + touched,
                object.cost(image.px[at]) + far + missed,
            );
            let low = a.min(b);
            (a - low, b - low)
        };
        field.costs = (0..w * h).map(cost).collect();
        side = field.cut_in_two_steps();
        let of = |want: bool| {
            let on = field.px.iter().zip(&side).filter(|(_, s)| **s == want);
            on.map(|(p, _)| *p).collect()
        };
        (inside, outside) = (of(true), of(false));
    }
    if side.is_empty() {
        return reached.to_vec();
    }
    let kept = |at: usize| {
        let (x, y) = (
            (at % image.w) as i32 - window.x,
            (at / image.w) as i32 - window.y,
        );
        let within = x >= 0 && y >= 0 && x < window.w && y < window.h;
        within && side[y as usize * w + x as usize]
    };
    connected(image, core, kept)
}

/// The pixels that hang together with the stroke.
fn connected(image: &Image, core: &[bool], kept: impl Fn(usize) -> bool) -> Vec<bool> {
    let (w, h) = (image.w, image.h);
    let mut out = vec![false; w * h];
    let mut queue: VecDeque<usize> = (0..w * h).filter(|&i| core[i] && kept(i)).collect();
    queue.iter().for_each(|&i| out[i] = true);
    while let Some(i) = queue.pop_front() {
        for j in beside(i, w, h) {
            if !out[j] && kept(j) {
                out[j] = true;
                queue.push_back(j);
            }
        }
    }
    out
}
