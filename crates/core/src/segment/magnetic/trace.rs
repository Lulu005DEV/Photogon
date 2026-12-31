//! The way of the Magnetic Lasso from one point to the next.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::{Lasso, Pt};

impl Lasso {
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
        self.straightened(&out)
    }

    /// Where there is no edge to follow every way costs the same; there the
    /// path goes straight.
    fn straightened(&self, path: &[Pt]) -> Vec<Pt> {
        let bare = |p: &Pt| self.strength[self.index(*p)] <= 0.0;
        let mut out: Vec<Pt> = Vec::with_capacity(path.len());
        let mut at = 0;
        while at < path.len() {
            let run = path[at..].iter().take_while(|p| bare(p)).count();
            if run < 3 {
                out.push(path[at]);
                at += 1;
                continue;
            }
            // From the edge before it to the edge after it, if there are any.
            let from = out.pop().unwrap_or(path[at]);
            let to = path[(at + run).min(path.len() - 1)];
            out.extend(line(from, to));
            at += run + 1;
        }
        out
    }
}

/// The pixels of a straight line, both ends included.
fn line(a: Pt, b: Pt) -> impl Iterator<Item = Pt> {
    let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
    let on =
        move |a: i32, b: i32, i: i32| a + ((b - a) as f32 * i as f32 / n as f32).round() as i32;
    (0..=n).map(move |i| (on(a.0, b.0, i), on(a.1, b.1, i)))
}
