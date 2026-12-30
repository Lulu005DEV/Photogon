//! The last step of filling a hole: every pixel is copied from the middle of
//! its own best match, which keeps the grain, and then the steps where pixels
//! from different places meet are evened out. What is kept is how each pixel
//! differs from its neighbours where it came from (Pérez and others, "Poisson
//! Image Editing", 2003), and the known pixels around the hole stay as they
//! are.

use super::grid::{Grid, P};
use super::matcher::{Field, NONE};

/// Rounds of evening out. More would only matter for very wide slopes.
const ROUNDS: usize = 120;
/// How far each round goes beyond the plain average, to get there sooner.
const EAGER: f32 = 1.7;

/// `meet`: the steps are evened out.
pub(super) fn meld(g: &mut Grid, field: &Field, meet: bool) {
    let (w, h) = (g.w, g.h);
    let source = |i: usize| -> Option<(i64, i64)> {
        let s = field[i];
        (g.hole[i] && s != NONE).then_some((i64::from(s[0]), i64::from(s[1])))
    };
    let read = |x: i64, y: i64| -> Option<P> {
        let inside = x >= 0 && y >= 0 && x < w as i64 && y < h as i64;
        let i = y.max(0) as usize * w + x.max(0) as usize;
        (inside && !g.hole[i]).then(|| g.px[i])
    };
    let mut out = g.px.clone();
    let mut cells: Vec<(usize, Vec<(usize, P)>)> = Vec::new();
    for (i, slot) in out.iter_mut().enumerate() {
        let Some((sx, sy)) = source(i) else {
            continue;
        };
        let Some(own) = read(sx, sy) else {
            continue;
        };
        *slot = own;
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        let mut around = Vec::with_capacity(4);
        for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                continue;
            }
            let n = ny as usize * w + nx as usize;
            // The step from the neighbour to this pixel, as it was where one
            // of the two came from. It is the first one's place, whichever
            // side asks, and not the average, which would lose grain.
            let here = read(sx + dx, sy + dy).map(|there| [0, 1, 2, 3].map(|k| own[k] - there[k]));
            let there = source(n).and_then(|(tx, ty)| {
                let (a, b) = (read(tx - dx, ty - dy)?, read(tx, ty)?);
                Some([0, 1, 2, 3].map(|k| a[k] - b[k]))
            });
            let step = if i < n {
                here.or(there)
            } else {
                there.or(here)
            };
            let step = step.unwrap_or_default();
            around.push((n, step));
        }
        if !around.is_empty() {
            cells.push((i, around));
        }
    }
    if !meet {
        g.px = out;
        return;
    }
    let copied = out.clone();
    for round in 0..ROUNDS {
        // The last rounds go straight to the average, so nothing swings.
        let eager = if round + 6 > ROUNDS { 1.0 } else { EAGER };
        let mut settle = |(i, around): &(usize, Vec<(usize, P)>)| {
            let count = around.len() as f32;
            for k in 0..4 {
                let want: f32 = around.iter().map(|(n, s)| out[*n][k] + s[k]).sum();
                out[*i][k] += (want / count - out[*i][k]) * eager;
            }
        };
        if round % 2 == 0 {
            cells.iter().for_each(&mut settle);
        } else {
            cells.iter().rev().for_each(&mut settle);
        }
    }
    // Among many small pieces the steps do not agree with each other, and
    // evening them out takes grain away. There it is put back.
    let fine = |px: &[P], i: usize| -> P {
        let (x, y) = (i % w, i / w);
        let mut sum = [0.0f32; 5];
        for ny in y.saturating_sub(1)..(y + 2).min(h) {
            for nx in x.saturating_sub(1)..(x + 2).min(w) {
                (0..4).for_each(|k| sum[k] += px[ny * w + nx][k]);
                sum[4] += 1.0;
            }
        }
        [0, 1, 2, 3].map(|k| px[i][k] - sum[k] / sum[4])
    };
    let apart = |i: usize, n: usize| {
        let step =
            |a: usize, b: usize| (a % w).abs_diff(b % w) as i64 + (a / w).abs_diff(b / w) as i64;
        source(i)
            .zip(source(n))
            .is_some_and(|(a, b)| (a.0 - b.0).abs() + (a.1 - b.1).abs() != step(i, n))
    };
    for (i, around) in &cells {
        let mut now = out[*i];
        if around.iter().filter(|(n, _)| apart(*i, *n)).count() >= 2 {
            let (had, has) = (fine(&copied, *i), fine(&out, *i));
            (0..4).for_each(|k| now[k] += had[k] - has[k]);
        }
        g.px[*i] = now.map(|v| v.clamp(0.0, 1.0));
    }
}
