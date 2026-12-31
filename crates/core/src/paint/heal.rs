//! Healing: take texture from the source, then shift its tones so that they
//! meet the surroundings of the painted area without a seam.

use super::carried::blend;
use super::{CloneSource, Onto, can_paint, selection_weights};
use crate::composite::render;
use crate::depth::Px;
use crate::doc::{Document, LayerId};
use crate::geom::{IRect, beside};
use crate::tile::Plane;

pub(super) type Tone = [f32; 3];

/// Fills the free cells with a smooth surface through the fixed ones (Laplace's
/// equation), solving a half-size copy first so that large areas converge.
pub(super) fn solve(values: &mut [Tone], fixed: &[bool], w: usize, h: usize) {
    if w > 8 && h > 8 {
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let mut coarse = vec![[0.0; 3]; cw * ch];
        let mut known = vec![0u32; cw * ch];
        for i in (0..w * h).filter(|&i| fixed[i]) {
            let c = (i / w / 2) * cw + (i % w) / 2;
            for k in 0..3 {
                coarse[c][k] += values[i][k];
            }
            known[c] += 1;
        }
        for (cell, &n) in coarse.iter_mut().zip(&known) {
            *cell = cell.map(|v| v / n.max(1) as f32);
        }
        let pinned: Vec<bool> = known.iter().map(|&n| n > 0).collect();
        solve(&mut coarse, &pinned, cw, ch);
        for i in (0..w * h).filter(|&i| !fixed[i]) {
            values[i] = coarse[(i / w / 2) * cw + (i % w) / 2];
        }
    }
    let free: Vec<usize> = (0..w * h).filter(|&i| !fixed[i]).collect();
    for _ in 0..40 {
        for &i in &free {
            let mut sum = [0.0; 3];
            let mut n = 0.0;
            for j in beside(i, w, h) {
                for k in 0..3 {
                    sum[k] += values[j][k];
                }
                n += 1.0;
            }
            if n > 0.0 {
                // Over-relaxation speeds up convergence.
                for k in 0..3 {
                    values[i][k] += 1.6 * (sum[k] / n - values[i][k]);
                }
            }
        }
    }
}

/// What has to be added to `from` in the covered part so that it meets
/// `there` round it without a seam.
pub(crate) fn shifts(
    there: &[Px],
    from: &[Px],
    covered: &[u8],
    (w, h): (usize, usize),
    clear: bool,
) -> Vec<Tone> {
    let fixed: Vec<bool> = covered.iter().map(|&c| c == 0).collect();
    let mut shift: Vec<Tone> = (0..w * h)
        .map(|i| {
            let (d, s) = (there[i], from[i]);
            let usable = fixed[i] && d[3] > 0.0 && s[3] > 0.0;
            let known = if clear { [0.0; 4] } else { d };
            [0, 1, 2].map(|k| if usable { known[k] - s[k] } else { 0.0 })
        })
        .collect();
    solve(&mut shift, &fixed, w, h);
    shift
}

/// Heals the area covered by `coverage` (canvas space) on a layer.
pub fn heal(
    doc: &mut Document,
    id: LayerId,
    coverage: &Plane<u8>,
    source: &CloneSource,
    opacity: f32,
) -> bool {
    heal_onto(doc, id, coverage, source, Onto::plain(opacity), false)
}

/// As `heal`, laid onto the layer the way `onto` says. A `clear` source
/// brings only its detail: what differs from the source's own surroundings
/// is added to the pixels that are there (Patch's Transparent).
pub fn heal_onto(
    doc: &mut Document,
    id: LayerId,
    coverage: &Plane<u8>,
    source: &CloneSource,
    onto: Onto,
    clear: bool,
) -> bool {
    let how = if clear { Lay::Detail } else { Lay::Tones };
    lay_onto(doc, id, coverage, source, onto, how)
}

/// How the pixels of the source meet the ones around them.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Lay {
    /// All of it takes on their tones.
    Tones,
    /// Only what differs from the source's own surroundings comes over.
    Detail,
    /// What lies behind an edge of its own keeps its colors.
    Thing,
}

pub(super) fn lay_onto(
    doc: &mut Document,
    id: LayerId,
    coverage: &Plane<u8>,
    source: &CloneSource,
    onto: Onto,
    how: Lay,
) -> bool {
    if !doc.is_rgb() {
        return doc.in_rgb(id, onto.seen, |doc, seen| {
            lay_onto(doc, id, coverage, source, onto.seeing(seen), how)
        });
    }
    let clear = how == Lay::Detail;
    let canvas = doc.canvas();
    let rect: IRect = coverage.content_bounds().inflate(1).intersect(canvas);
    if rect.is_empty() || !can_paint(doc, id) {
        return false;
    }
    let weights = selection_weights(doc, rect);
    let covered = coverage.read_rect(rect);
    let from = source.read(doc, rect);
    let there = onto.seen.map(|view| render(view, rect));
    let Some(own) = doc.layer(id) else {
        return false;
    };
    let mut pixels = own.read_canvas(rect);
    let there = there.unwrap_or_else(|| pixels.clone());
    let (w, h) = (rect.w as usize, rect.h as usize);
    let (shift, shown) = match how {
        Lay::Thing => blend((doc, source, rect), (&there, &from), &covered),
        _ => (shifts(&there, &from, &covered, (w, h), clear), Vec::new()),
    };
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    for (i, px) in pixels.iter_mut().enumerate() {
        let amount = onto.amount(covered[i], weights[i]) * shown.get(i).unwrap_or(&1.0);
        if amount <= 0.0 || from[i][3] <= 0.0 {
            continue;
        }
        let base = if clear { there[i] } else { [0.0; 4] };
        let healed = [0, 1, 2].map(|k| (base[k] + from[i][k] + shift[i][k]).max(0.0));
        let alpha = if clear { there[i][3] } else { from[i][3] };
        *px = onto.lay(*px, [healed[0], healed[1], healed[2], alpha], amount);
    }
    layer.write_painted(rect, &pixels);
    true
}
