//! Cutout: flat shapes in a few steps of lightness, like pieces of paper.

use rayon::prelude::*;

use super::Values;
use super::paper::{self, Rgb, Work, light, mix, stepped};
use crate::filter::blur::gaussian;

/// The shapes' edges are made smooth step by step. Softening the colors
/// themselves would pass through every step in between where a light shape
/// meets a dark one, and leave thin rings there.
pub(super) fn cutout(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let radius = 1 + (v[1] * 1.6) as usize + (3.0 - v[2]) as usize * 2;
    let daubs = paper::daubs(&w.daubs(radius), w.w, w.h, radius);
    let sigma = radius as f32 * 0.45;
    let levels = v[0].max(1.0);
    let step = |c: Rgb| (light(c) * levels).round().clamp(0.0, levels);
    let steps: Vec<f32> = daubs.par_iter().map(|c| step(*c)).collect();
    // How much of each step is around a pixel, and its color there: the
    // largest share so far and the one after it.
    let mut best = vec![[(0.0f32, [0.0f32; 3]); 2]; daubs.len()];
    for n in 0..=levels as usize {
        let on = |i: usize| f32::from(u8::from(steps[i] == n as f32));
        let plane = |of: &(dyn Fn(usize) -> f32 + Sync)| -> Vec<f32> {
            let mut out: Vec<f32> = (0..daubs.len()).into_par_iter().map(of).collect();
            gaussian(&mut out, w.w, w.h, sigma);
            out
        };
        if !steps.contains(&(n as f32)) {
            continue;
        }
        let share = plane(&on);
        let color = [0, 1, 2].map(|c| plane(&|i| on(i) * daubs[i][c]));
        best.par_iter_mut().enumerate().for_each(|(i, best)| {
            let s = share[i];
            if s > best[1].0 {
                best[1] = (s, [0, 1, 2].map(|c| color[c][i] / s));
                if s > best[0].0 {
                    best.swap(0, 1);
                }
            }
        });
    }
    w.done(|i| {
        let [(most, a), (next, b)] = best[i];
        // About a pixel between two shapes is mixed.
        let past = ((most - next) * sigma * 1.25).clamp(0.0, 1.0);
        let (a, b) = (stepped(a, levels), stepped(b, levels));
        if next > 0.0 {
            mix(b, a, 0.5 + past / 2.0)
        } else {
            a
        }
    })
}
