//! The first guess for a hole: from its rim inwards, each pixel is taken from
//! where what is known around it fits best. A smooth guess would draw smooth
//! pieces to it.

use rayon::prelude::*;

use super::grid::Grid;
use super::matcher::{Field, Matcher, NONE};

/// At most so many places are compared with for one pixel.
const PLACES: usize = 6000;

/// Fills the hole of `g` and says where each of its pixels came from. `None`
/// when there is nowhere to take a piece from.
pub(super) fn peel(g: &mut Grid, r: usize, depth: &[f32]) -> Option<Field> {
    let (w, h) = (g.w, g.h);
    let mut order: Vec<usize> = (0..w * h).filter(|&i| g.hole[i]).collect();
    order.sort_by(|&a, &b| depth[a].total_cmp(&depth[b]));
    let sources = Matcher::new(g, r, depth).sources;
    let every = sources.len().div_ceil(PLACES).max(1);
    if sources.is_empty() {
        return None;
    }
    let mut field = vec![NONE; w * h];
    let mut done: Vec<bool> = g.hole.iter().map(|v| !v).collect();
    let mut from = 0;
    while from < order.len() {
        let ring = depth[order[from]].ceil();
        let to = from + order[from..].partition_point(|&i| depth[i] <= ring);
        let found: Vec<(usize, [u16; 2])> = order[from..to]
            .par_iter()
            .map(|&i| (i, best(g, r, &done, i, sources.iter().step_by(every))))
            .collect();
        for (i, s) in found {
            let at = usize::from(s[1]) * w + usize::from(s[0]);
            g.px[i] = g.px[at];
            g.busy[i] = g.busy[at];
            field[i] = s;
            done[i] = true;
        }
        from = to.max(from + 1);
    }
    Some(field)
}

/// The place that is most like what is `done` around pixel `i`.
fn best<'a>(
    g: &Grid,
    r: usize,
    done: &[bool],
    i: usize,
    places: impl Iterator<Item = &'a [u16; 2]>,
) -> [u16; 2] {
    let (w, h) = (g.w as i64, g.h as i64);
    let (x, y, r) = ((i as i64) % w, (i as i64) / w, r as i64);
    let around = (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)));
    let known: Vec<(usize, i64)> = around
        .filter(|(dx, dy)| (0..w).contains(&(x + dx)) && (0..h).contains(&(y + dy)))
        .map(|(dx, dy)| (((y + dy) * w + x + dx) as usize, dy * w + dx))
        .filter(|(j, _)| done[*j])
        .collect();
    let mut least = (f32::MAX, NONE);
    for s in places {
        let at = i64::from(s[1]) * w + i64::from(s[0]);
        let mut sum = 0.0;
        for (j, by) in &known {
            sum += g.unlike(*j, (at + by) as usize);
            if sum >= least.0 {
                break;
            }
        }
        if sum < least.0 {
            least = (sum, *s);
        }
    }
    least.1
}
