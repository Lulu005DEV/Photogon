//! Magnetic Lasso: a live-wire that follows the strongest edges between the
//! last fastening point and the cursor (Dijkstra over an edge-cost map).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::image::{Image, edge_strength};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LassoSettings {
    /// How far from the cursor to look for an edge, in pixels.
    pub width: u32,
    /// Edges weaker than this share of the strongest edge are ignored (0..1).
    pub contrast: f32,
    /// Pixels between automatic fastening points.
    pub frequency: u32,
}

impl Default for LassoSettings {
    fn default() -> Self {
        Self {
            width: 10,
            contrast: 0.1,
            frequency: 40,
        }
    }
}

type Pt = (i32, i32);

pub struct Lasso {
    w: i32,
    h: i32,
    strength: Vec<f32>,
    settings: LassoSettings,
    anchors: Vec<Pt>,
    path: Vec<Pt>,
    segments: Vec<usize>,
    live: Vec<Pt>,
}

impl Lasso {
    pub fn new(image: &Image, settings: LassoSettings) -> Self {
        let mut strength = edge_strength(image);
        let top = strength.iter().copied().fold(1e-6, f32::max);
        for s in &mut strength {
            *s /= top;
            if *s < settings.contrast {
                *s = 0.0;
            }
        }
        Self {
            w: image.w as i32,
            h: image.h as i32,
            strength,
            settings,
            anchors: Vec::new(),
            path: Vec::new(),
            segments: Vec::new(),
            live: Vec::new(),
        }
    }

    fn index(&self, p: Pt) -> usize {
        p.1 as usize * self.w as usize + p.0 as usize
    }

    /// The strongest edge pixel within the search width of `p`.
    fn snap(&self, p: Pt) -> Pt {
        let p = (p.0.clamp(0, self.w - 1), p.1.clamp(0, self.h - 1));
        let r = self.settings.width as i32;
        let mut best = (self.strength[self.index(p)] * 0.99, p);
        for y in (p.1 - r).max(0)..=(p.1 + r).min(self.h - 1) {
            for x in (p.0 - r).max(0)..=(p.0 + r).min(self.w - 1) {
                let s = self.strength[self.index((x, y))];
                if s > best.0 {
                    best = (s, (x, y));
                }
            }
        }
        best.1
    }

    /// The cheapest path along edges from `from` to `to`, both included.
    pub fn trace(&self, from: Pt, to: Pt) -> Vec<Pt> {
        let reach = 24 + ((from.0 - to.0).abs().max((from.1 - to.1).abs())) / 2;
        let (x0, x1) = (from.0.min(to.0) - reach, from.0.max(to.0) + reach);
        let (y0, y1) = (from.1.min(to.1) - reach, from.1.max(to.1) + reach);
        let (x0, y0) = (x0.max(0), y0.max(0));
        let (x1, y1) = (x1.min(self.w - 1), y1.min(self.h - 1));
        let ww = (x1 - x0 + 1) as usize;
        let local = |p: Pt| (p.1 - y0) as usize * ww + (p.0 - x0) as usize;
        let size = ww * (y1 - y0 + 1) as usize;
        let mut dist = vec![u32::MAX; size];
        let mut before = vec![usize::MAX; size];
        let mut heap = BinaryHeap::new();
        dist[local(from)] = 0;
        heap.push(Reverse((0u32, local(from))));
        let goal = local(to);
        while let Some(Reverse((d, i))) = heap.pop() {
            if i == goal {
                break;
            }
            if d > dist[i] {
                continue;
            }
            let (px, py) = ((i % ww) as i32 + x0, (i / ww) as i32 + y0);
            for (dx, dy) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let q = (px + dx, py + dy);
                if q.0 < x0 || q.0 > x1 || q.1 < y0 || q.1 > y1 {
                    continue;
                }
                let step = 50.0 + 950.0 * (1.0 - self.strength[self.index(q)]);
                let step = if dx != 0 && dy != 0 {
                    step * 1.414
                } else {
                    step
                };
                let nd = d + step as u32;
                let j = local(q);
                if nd < dist[j] {
                    dist[j] = nd;
                    before[j] = i;
                    heap.push(Reverse((nd, j)));
                }
            }
        }
        let mut out = vec![to];
        let mut at = goal;
        while before[at] != usize::MAX {
            at = before[at];
            out.push(((at % ww) as i32 + x0, (at / ww) as i32 + y0));
        }
        out.reverse();
        out
    }
}

impl Lasso {
    pub fn is_started(&self) -> bool {
        !self.anchors.is_empty()
    }

    pub fn anchors(&self) -> &[Pt] {
        &self.anchors
    }

    pub fn start(&mut self, p: Pt) {
        let p = self.snap(p);
        self.anchors = vec![p];
        self.path = vec![p];
        self.segments.clear();
        self.live.clear();
    }

    /// Updates the live segment for a cursor at `p`. May fasten a point when
    /// the path behind the cursor has stopped changing.
    pub fn hover(&mut self, p: Pt) {
        let Some(&last) = self.anchors.last() else {
            return;
        };
        let before = std::mem::take(&mut self.live);
        self.live = self.trace(last, self.snap(p));
        let common = before
            .iter()
            .zip(&self.live)
            .take_while(|(a, b)| a == b)
            .count();
        let gap = (self.settings.frequency as usize).max(4);
        if common > gap {
            self.fasten(common - 1 - gap / 2);
        }
    }

    /// Fastens at index `k` of the live segment.
    fn fasten(&mut self, k: usize) {
        let point = self.live[k];
        self.segments.push(k);
        self.path.extend(self.live[1..=k].iter().copied());
        self.anchors.push(point);
        let rest: Vec<Pt> = self.live[k..].to_vec();
        self.live = rest;
    }

    /// Fastens the live segment where the cursor is.
    pub fn click(&mut self, p: Pt) {
        if !self.is_started() {
            self.start(p);
            return;
        }
        self.hover(p);
        if self.live.len() > 1 {
            self.fasten(self.live.len() - 1);
        }
    }

    /// Takes the last fastening point back.
    pub fn undo_anchor(&mut self) {
        if self.anchors.len() > 1 {
            self.anchors.pop();
            let n = self.segments.pop().unwrap_or(0);
            let keep = self.path.len().saturating_sub(n);
            self.path.truncate(keep.max(1));
            self.live.clear();
        }
    }

    /// The outline so far, including the live segment, as polygon points.
    pub fn outline(&self) -> Vec<(f32, f32)> {
        let live = self.live.iter().skip(1);
        let all = self.path.iter().chain(live);
        all.map(|&(x, y)| (x as f32 + 0.5, y as f32 + 0.5))
            .collect()
    }

    /// The closed outline: the live segment is dropped and a path back to the
    /// first point is traced.
    pub fn close(&self) -> Vec<(f32, f32)> {
        let (Some(&first), Some(&last)) = (self.anchors.first(), self.anchors.last()) else {
            return Vec::new();
        };
        let back = self.trace(last, first);
        let all = self.path.iter().chain(back.iter().skip(1));
        all.map(|&(x, y)| (x as f32 + 0.5, y as f32 + 0.5))
            .collect()
    }
}
