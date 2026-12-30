//! Which corner of one picture is which corner of the other.

use rayon::prelude::*;

use super::corners::Corner;

/// A place in the first picture and the same place in the second.
pub(super) type Pair = ((f64, f64), (f64, f64));

fn apart(a: &Corner, b: &Corner) -> u32 {
    a.bits
        .iter()
        .zip(&b.bits)
        .map(|(x, y)| (x ^ y).count_ones())
        .sum()
}

/// The nearest corner in `others`, if it is clearly nearer than the next one
/// at another place.
fn nearest(one: &Corner, others: &[Corner]) -> Option<usize> {
    let mut best = (u32::MAX, 0usize);
    for (i, other) in others.iter().enumerate() {
        let d = apart(one, other);
        if d < best.0 {
            best = (d, i);
        }
    }
    let here = others.get(best.1)?.at;
    let second = others
        .iter()
        .filter(|o| (o.at.0 - here.0).hypot(o.at.1 - here.1) > 6.0)
        .map(|o| apart(one, o))
        .min()
        .unwrap_or(256);
    (best.0 < 70 && (best.0 as f32) < 0.82 * second as f32).then_some(best.1)
}

/// Pairs that choose each other.
pub(super) fn pairs(a: &[Corner], b: &[Corner]) -> Vec<Pair> {
    let there: Vec<Option<usize>> = a.par_iter().map(|c| nearest(c, b)).collect();
    let back: Vec<Option<usize>> = b.par_iter().map(|c| nearest(c, a)).collect();
    let point = |c: &Corner| (f64::from(c.at.0), f64::from(c.at.1));
    there
        .iter()
        .enumerate()
        .filter_map(|(i, j)| {
            let j = (*j)?;
            let same = back[j].is_some_and(|k| {
                let (p, q) = (a[i].at, a[k].at);
                (p.0 - q.0).hypot(p.1 - q.1) < 4.0
            });
            same.then(|| (point(&a[i]), point(&b[j])))
        })
        .collect()
}
