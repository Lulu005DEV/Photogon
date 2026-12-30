//! Edges of the selection, for the marching-ants display.

use crate::geom::IRect;
use crate::tile::Plane;

/// Beyond this many edges only the bounding box is reported.
const LIMIT: usize = 60_000;

pub type Segment = [(i32, i32); 2];

/// Straight runs separating pixels at least half selected from the rest.
pub fn outline(selection: &Plane<u8>) -> Vec<Segment> {
    let bounds = selection.bounds_where(|&v| v >= 128);
    if bounds.is_empty() {
        return Vec::new();
    }
    let rect = bounds.inflate(1);
    let data = selection.read_rect(rect);
    let (w, h) = (rect.w as usize, rect.h as usize);
    let on = |x: usize, y: usize| data[y * w + x] >= 128;
    let mut out = Vec::new();
    // Horizontal edges between row y-1 and row y.
    for y in 1..h {
        runs(
            w,
            |x| on(x, y - 1) != on(x, y),
            |a, b| {
                let y = rect.y + y as i32;
                out.push([(rect.x + a as i32, y), (rect.x + b as i32, y)]);
            },
        );
        if out.len() > LIMIT {
            return frame(bounds);
        }
    }
    for x in 1..w {
        runs(
            h,
            |y| on(x - 1, y) != on(x, y),
            |a, b| {
                let x = rect.x + x as i32;
                out.push([(x, rect.y + a as i32), (x, rect.y + b as i32)]);
            },
        );
        if out.len() > LIMIT {
            return frame(bounds);
        }
    }
    out
}

/// Calls `emit` with each half-open range where `edge` holds.
fn runs(len: usize, edge: impl Fn(usize) -> bool, mut emit: impl FnMut(usize, usize)) {
    let mut start = None;
    for i in 0..len {
        match (edge(i), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                emit(s, i);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        emit(s, len);
    }
}

fn frame(r: IRect) -> Vec<Segment> {
    let (a, b) = ((r.x, r.y), (r.right(), r.y));
    let (c, d) = ((r.right(), r.bottom()), (r.x, r.bottom()));
    vec![[a, b], [b, c], [d, c], [a, d]]
}
