//! The last step of filling a hole: every pixel is copied from the middle of
//! its own best match, which keeps the grain, and then the steps where pixels
//! from different places meet are evened out. What is kept is how each pixel
//! differs from its neighbours where it came from (Pérez and others, "Poisson
//! Image Editing", 2003), and the known pixels around the hole stay as they
//! are.

use super::even::{ALONE, Tied, evened};
use super::grid::{Grid, P};
use super::matcher::{Field, NONE};
use crate::filter::blur::box_blur;
use rayon::prelude::*;

/// Steps much larger than this between two pieces are an edge of the picture
/// and stay: evened out they would be a smear.
const EDGE: f32 = 0.09;
/// Colors that change slower than this from pixel to pixel are the light of
/// the place they come from. In the hole the light is what its rim says.
const SHADE: f32 = 0.0015;
/// What changes within so many pixels is not the light.
const WIDE: usize = 6;
/// How much each pixel holds on to the color it came with.
const OWN: f32 = 0.0002;

/// A neighbor of a pixel, and the step from it to the pixel.
struct Link {
    to: usize,
    step: P,
}

/// The known pixels without what is small in them.
fn slow(g: &Grid) -> Vec<P> {
    let (w, h) = (g.w, g.h);
    let wide = |of: &(dyn Fn(usize) -> f32 + Sync)| -> Vec<f32> {
        let mut plane: Vec<f32> = (0..w * h).into_par_iter().map(of).collect();
        (0..2).for_each(|_| box_blur(&mut plane, w, h, WIDE));
        plane
    };
    let known = |i: usize| if g.hole[i] { 0.0 } else { 1.0 };
    let much = wide(&known);
    let each = [0, 1, 2, 3].map(|k| wide(&|i| known(i) * g.px[i][k]));
    let one = |i: usize| [0, 1, 2, 3].map(|k| each[k][i] / much[i].max(1e-4));
    (0..w * h).into_par_iter().map(one).collect()
}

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
    let slow = slow(g);
    let step = |ax: i64, ay: i64, bx: i64, by: i64| -> Option<P> {
        let (a, b) = (read(ax, ay)?, read(bx, by)?);
        let (m, n) = ((ay * w as i64 + ax) as usize, (by * w as i64 + bx) as usize);
        let shade = [0, 1, 2, 3].map(|k| slow[m][k] - slow[n][k]);
        let most = shade.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        let off = 1.0 / (1.0 + (most / SHADE).powi(4));
        Some([0, 1, 2, 3].map(|k| a[k] - b[k] - shade[k] * off))
    };
    let mut out = g.px.clone();
    let mut cells: Vec<(usize, Vec<Link>)> = Vec::new();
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
            let here = step(sx, sy, sx + dx, sy + dy);
            let there = source(n).and_then(|(tx, ty)| step(tx - dx, ty - dy, tx, ty));
            let by = if i < n {
                here.or(there)
            } else {
                there.or(here)
            };
            around.push(Link {
                to: n,
                step: by.unwrap_or_default(),
            });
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
    let mut place = vec![u32::MAX; w * h];
    for (n, (i, _)) in cells.iter().enumerate() {
        place[*i] = n as u32;
    }
    let tied = |(i, around): &(usize, Vec<Link>)| {
        let mut t = Tied {
            at: ((i % w) as u32, (i / w) as u32),
            held: OWN,
            want: [0.0; 4],
            near: ALONE,
        };
        for (l, slot) in around.iter().zip(&mut t.near) {
            let off = [0, 1, 2, 3].map(|k| copied[l.to][k] + l.step[k] - copied[*i][k]);
            let far = off.iter().fold(0.0f32, |a, v| a.max(v.abs()));
            let hold = 1.0 / (1.0 + (far / EDGE).powi(4));
            (0..4).for_each(|k| t.want[k] += off[k] * hold);
            match place[l.to] {
                u32::MAX => t.held += hold,
                n => *slot = (n, hold),
            }
        }
        t
    };
    let by = evened(cells.iter().map(tied).collect());
    for ((i, _), by) in cells.iter().zip(by) {
        (0..4).for_each(|k| out[*i][k] += by[k]);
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
        if around.iter().filter(|l| apart(*i, l.to)).count() >= 2 {
            let (had, has) = (fine(&copied, *i), fine(&out, *i));
            (0..4).for_each(|k| now[k] += had[k] - has[k]);
        }
        g.px[*i] = now.map(|v| v.clamp(0.0, 1.0));
    }
}
