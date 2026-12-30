//! Filling a hole with the help of something that knows what pictures look
//! like (a trained model). It sees one square of a fixed size at a time, so
//! a large hole is first filled small. That gives the shapes; the fine grain
//! is then taken from the places in the photo that look most like each spot
//! (after Yi and others, "Contextual Residual Aggregation", 2020).

use std::fmt::Debug;

use super::grid::{Grid, P};
use super::matcher::{Field, Matcher, NONE};
use super::scale::{enlarged, reduced};
use crate::filter::distance::distance_to;
use crate::paint::rng::Rng;

/// Fills holes in squares of a fixed size.
pub trait Filler: Debug + Send + Sync {
    /// The side of the square, in pixels.
    fn side(&self) -> usize;
    /// The square with its hole filled, or `None` if that failed.
    fn fill(&self, rgb: Vec<[f32; 3]>, hole: &[bool]) -> Option<Vec<[f32; 3]>>;
}

/// Patches of this radius are compared to find grain.
const RADIUS: usize = 3;

/// A part of the grid: left, top, right and bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Area(pub usize, pub usize, pub usize, pub usize);

impl Area {
    fn side(self) -> usize {
        (self.2 - self.0).max(self.3 - self.1)
    }

    fn joined(self, o: Self) -> Self {
        Self(
            self.0.min(o.0),
            self.1.min(o.1),
            self.2.max(o.2),
            self.3.max(o.3),
        )
    }

    /// Whether two holes are so close that one square shows both anyway.
    pub fn close(self, o: Self) -> bool {
        let gap = self.side().max(o.side()) / 4 + 16;
        self.0 < o.2 + gap && o.0 < self.2 + gap && self.1 < o.3 + gap && o.1 < self.3 + gap
    }

    /// A square around the hole, twice as wide as it and at least `least`,
    /// moved so that it lies on the picture as far as it fits.
    fn seen(self, least: usize, w: usize, h: usize) -> Self {
        let side = (self.side() * 2).max(least);
        let place = |from: usize, to: usize, all: usize| {
            let side = side.min(all);
            let start = ((from + to) / 2).saturating_sub(side / 2).min(all - side);
            (start, start + side)
        };
        let (x, y) = (place(self.0, self.2, w), place(self.1, self.3, h));
        Self(x.0, y.0, x.1, y.1)
    }
}

/// The holes of a grid, those close to each other as one.
pub(super) fn holes(g: &Grid) -> Vec<Area> {
    let mut seen = vec![false; g.hole.len()];
    let mut all: Vec<Area> = Vec::new();
    for start in 0..g.hole.len() {
        if !g.hole[start] || seen[start] {
            continue;
        }
        let mut stack = vec![start];
        seen[start] = true;
        let mut area = Area(g.w, g.h, 0, 0);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % g.w, i / g.w);
            area = area.joined(Area(x, y, x + 1, y + 1));
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < g.w).then(|| i + 1),
                (y > 0).then(|| i - g.w),
                (y + 1 < g.h).then(|| i + g.w),
            ];
            for j in near.into_iter().flatten() {
                if g.hole[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        while let Some(i) = all.iter().position(|a| a.close(area)) {
            area = area.joined(all.swap_remove(i));
        }
        all.push(area);
    }
    all
}

/// Fills all holes. The hole of the grid that comes back is the old one.
pub(super) fn fill_by(mut g: Grid, filler: &dyn Filler) -> Option<Grid> {
    let old = g.hole.clone();
    if g.px.iter().zip(&old).any(|(p, hole)| !hole && p[3] < 0.999) {
        // The model knows nothing of see-through pixels.
        return None;
    }
    for area in holes(&g) {
        let part = area.seen(filler.side(), g.w, g.h);
        let filled = one(&g, part, filler)?;
        let w = part.2 - part.0;
        for y in area.1..area.3 {
            for x in area.0..area.2 {
                let i = y * g.w + x;
                if g.hole[i] {
                    g.px[i] = filled[(y - part.1) * w + x - part.0];
                    g.hole[i] = false;
                }
            }
        }
    }
    g.hole = old;
    Some(g)
}

/// The pixels of one part, with its holes filled.
fn one(g: &Grid, part: Area, filler: &dyn Filler) -> Option<Vec<P>> {
    let (w, h) = (part.2 - part.0, part.3 - part.1);
    let at = |i: usize| (part.1 + i / w) * g.w + part.0 + i % w;
    // The fourth number says how much is known.
    let known: Vec<P> = (0..w * h)
        .map(|i| match g.hole[at(i)] {
            true => [0.0; 4],
            false => g.px[at(i)],
        })
        .collect();
    let side = filler.side();
    let factor = (w.max(h) as f32 / side as f32).max(1.0);
    let small = |v: usize| ((v as f32 / factor).round() as usize).clamp(1, side);
    let (sw, sh) = (small(w), small(h));
    let mut low = reduced(&known, (w, h), (sw, sh));
    let hole: Vec<bool> = low.iter().map(|p| p[3] < 0.999).collect();
    for p in &mut low {
        let much = p[3].max(1e-6);
        *p = [p[0] / much, p[1] / much, p[2] / much, 1.0];
    }
    let before = low.clone();
    // Beyond the edge the picture goes on as in a mirror.
    let mirrored = |v: usize, n: usize| {
        let v = v % (2 * n);
        if v < n { v } else { 2 * n - 1 - v }
    };
    let inner = |i: usize| mirrored(i / side, sh) * sw + mirrored(i % side, sw);
    let all = 0..side * side;
    let square = all.clone().map(|i| low[inner(i)]);
    let square = square.map(|p| [p[0], p[1], p[2]]).collect();
    let holes: Vec<bool> = all.map(|i| hole[inner(i)]).collect();
    let square = filler.fill(square, &holes)?;
    for i in (0..sw * sh).filter(|&i| hole[i]) {
        let p = square.get(i / sw * side + i % sw)?;
        low[i] = [p[0], p[1], p[2], 1.0];
    }
    if factor <= 1.0 {
        return Some(low);
    }
    let coarse = Grid {
        w: sw,
        h: sh,
        px: low,
        hole,
        barred: Vec::new(),
    };
    let field = likes(&coarse);
    let mut out = enlarged(&coarse.px, (sw, sh), (w, h));
    let smooth = enlarged(&before, (sw, sh), (w, h));
    let Some(field) = field else {
        return Some(out);
    };
    for i in (0..w * h).filter(|&i| known[i][3] < 1.0) {
        let (x, y) = (i % w, i / w);
        let (cx, cy) = (x * sw / w, y * sh / h);
        let from = field[cy * sw + cx];
        if from == NONE {
            continue;
        }
        let moved = |v: usize, to: u16, c: usize, all: usize| {
            let v = v as f32 + (f32::from(to) - c as f32) * factor;
            (v.round().max(0.0) as usize).min(all - 1)
        };
        let s = moved(y, from[1], cy, h) * w + moved(x, from[0], cx, w);
        if known[s][3] < 1.0 {
            continue;
        }
        for k in 0..3 {
            out[i][k] = (out[i][k] + known[s][k] - smooth[s][k]).clamp(0.0, 1.0);
        }
    }
    Some(out)
}

/// For each place in and near the hole, a place in the photo that looks like
/// it. Neighbours go to neighbours where they can.
fn likes(g: &Grid) -> Option<Field> {
    let known: Vec<bool> = g.hole.iter().map(|h| !h).collect();
    let depth = distance_to(&known, g.w, g.h);
    let m = Matcher::new(g, RADIUS, &depth);
    let mut rng = Rng::new(7);
    let mut field = m.random_field(&mut rng)?;
    (0..6).for_each(|i| m.sweep(&mut field, &mut rng, i % 2 == 0, f32::MAX));
    (0..4).for_each(|i| m.join(&mut field, i % 2 == 0));
    Some(field)
}
