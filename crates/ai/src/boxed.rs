//! The object in a box. The model gives three answers and says how sure it is
//! of each, but not which of them is meant: that is the one that also fills
//! the box. Of a box round nearly the whole picture it often finds what lies
//! behind the things in it, which runs along the box; then the rest is meant.

use crate::click::{Click, Found, Hint, Seen};
use crate::{Map, Result};
use places::{Rect, along, beside, cells, enclosed, middle};

mod places;

/// What counts as much as being quite sure: an answer as large as the box.
const FIT: f32 = 0.5;
/// What lies behind the things in a box takes nearly all of its sides, or
/// this share of them and not all of the middle, or some of them and little
/// of the middle.
const NEARLY: f32 = 0.9;
const BEHIND: (f32, f32) = (0.5, 0.85);
const SOME: (f32, f32) = (0.15, 0.4);
/// How many things are looked for in front of it.
const THINGS: usize = 4;
/// The new answer has to have so much in common with the thing.
const SAME: f32 = 0.6;

/// How well an answer answers a box.
fn worth(f: &Found, r: Rect) -> f32 {
    let on: Vec<usize> = cells(&f.map).collect();
    if on.is_empty() {
        return 0.0;
    }
    let fit = Rect::round(&on, f.map.w).like(r);
    f.sure + FIT * fit + 0.2 * middle_of(&f.map, r) - 0.3 * along(on.into_iter(), f.map.w, r)
}

/// How much an answer has of the middle of the box.
fn middle_of(m: &Map, r: Rect) -> f32 {
    let [l, t, right, b] = r.0;
    let (dx, dy) = ((right - l) / 4, (b - t) / 4);
    let inner = Rect([l + dx, t + dy, right - dx, b - dy]);
    let on = cells(m).filter(|i| inner.holds(i % m.w, i / m.w));
    on.count() as f32 / inner.area().max(1.0)
}

/// Whether an answer is what lies behind the things in the box.
fn is_behind(m: &Map, r: Rect) -> bool {
    let beside = along(cells(m), m.w, r);
    let middle = middle_of(m, r);
    let less = |(sides, inner): (f32, f32)| beside >= sides && middle < inner;
    beside >= NEARLY || less(BEHIND) || less(SOME)
}

/// What is in the box besides `behind`, piece by piece: the things that stand
/// free first, and none that merely sticks in from outside if one does.
fn things(behind: &Map, r: Rect) -> Vec<Vec<usize>> {
    let (w, h) = (behind.w, behind.h);
    let free = |i: usize| r.holds(i % w, i / w) && behind.data[i] <= 0.5;
    let mut seen = vec![false; w * h];
    let mut all: Vec<(f32, f32, Vec<usize>)> = Vec::new();
    for start in 0..w * h {
        if seen[start] || !free(start) {
            continue;
        }
        seen[start] = true;
        let (mut stack, mut piece) = (vec![start], Vec::new());
        while let Some(i) = stack.pop() {
            piece.push(i);
            for j in beside(i, w, h) {
                if !seen[j] && free(j) {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        let stuck = along(piece.iter().copied(), w, r);
        all.push((piece.len() as f32 / (1.0 + 10.0 * stuck), stuck, piece));
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let Some((most, stands)) = all.first().map(|a| (a.0, a.1 < 0.05)) else {
        return Vec::new();
    };
    all.retain(|a| a.0 > most * 0.2 && !(stands && a.1 > 0.08));
    all.into_iter().take(THINGS).map(|a| a.2).collect()
}

/// What was found in a box, in the small size the model gives.
pub struct Boxed {
    pub map: Map,
    /// The model saw what lies behind, and this is what stood before it: a
    /// look for the subject of the box may do better.
    pub before: bool,
}

impl Click {
    /// The object in a box (left, top, right and bottom), or the few that are
    /// in it. `on` is a place on it, if one is known.
    pub fn in_box(&self, seen: &Seen, r: [f32; 4], on: Option<(f32, f32)>) -> Result<Boxed> {
        let mut hints = vec![Hint::Box(r)];
        hints.extend(on.map(|(x, y)| Hint::On(x, y)));
        let best = self.fitting(seen, &hints, r)?;
        let place = Rect::of(r, seen.size(), &best.map);
        if on.is_some() || !is_behind(&best.map, place) {
            return Ok(Boxed {
                map: best.map,
                before: false,
            });
        }
        let mut out = Map {
            data: vec![0.0; best.map.data.len()],
            ..best.map
        };
        let found = things(&best.map, place);
        if found.is_empty() {
            return Ok(Boxed {
                map: best.map,
                before: true,
            });
        }
        for piece in found {
            for (o, v) in out.data.iter_mut().zip(self.thing(seen, &best.map, piece)?) {
                *o = o.max(v);
            }
        }
        Ok(Boxed {
            map: out,
            before: true,
        })
    }

    /// The answer that suits the box best.
    fn fitting(&self, seen: &Seen, hints: &[Hint], r: [f32; 4]) -> Result<Found> {
        let all = self.all(seen, hints)?;
        let how = |f: &Found| worth(f, Rect::of(r, seen.size(), &f.map));
        let best = all.into_iter().max_by(|a, b| how(a).total_cmp(&how(b)));
        best.ok_or(crate::Error::Damaged)
    }

    /// One thing in front of what lies behind: what the model makes of it when
    /// it is asked about it alone, or else what the other left free.
    fn thing(&self, seen: &Seen, behind: &Map, piece: Vec<usize>) -> Result<Vec<f32>> {
        let (w, h) = (behind.w, behind.h);
        let r = Rect::round(&piece, w).pixels(behind, seen.size(), 1.0);
        let mid = middle(&piece, w, h);
        let (sx, sy) = (seen.size().0 / w as f32, seen.size().1 / h as f32);
        let place = |v: usize, by: f32| (v as f32 + 0.5) * by;
        let on = Hint::On(place(mid % w, sx), place(mid / w, sy));
        let mut own = vec![0.0f32; w * h];
        for &i in &piece {
            own[i] = 1.0 - behind.data[i];
        }
        let mut best: Option<(f32, Map)> = None;
        for hints in [vec![Hint::Box(r)], vec![Hint::Box(r), on]] {
            for f in self.all(seen, &hints)? {
                let both = piece.iter().filter(|i| f.map.data[**i] > 0.5).count() as f32;
                let all = cells(&f.map).count() as f32 + piece.len() as f32 - both;
                let like = both / all.max(1.0);
                if like > best.as_ref().map_or(SAME, |b| b.0) {
                    best = Some((like, f.map));
                }
            }
        }
        let Some((_, mut found)) = best else {
            return Ok(own);
        };
        // What it leaves out in its middle is part of the thing if it was not
        // behind it.
        for i in enclosed(&found) {
            found.data[i] = found.data[i].max(own[i]);
        }
        Ok(found.data)
    }
}

#[cfg(test)]
mod tests;
