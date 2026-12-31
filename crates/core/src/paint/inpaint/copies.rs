//! Turned, mirrored and scaled copies of the picture to take pieces from. They
//! stand beside it on a wider sheet, so the search need not know about them.

use super::grid::{Grid, P};

/// A turn in degrees, a scale, and whether it is mirrored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Way {
    pub angle: f32,
    pub scale: f32,
    pub mirror: bool,
}

/// Clear room between two copies, so that no patch lies on both.
const GAP: usize = 8;

/// The sheet: the picture at the left and its copies at the right, no
/// larger than it is.
pub(super) fn beside(g: Grid, ways: &[Way]) -> Grid {
    if ways.is_empty() {
        return g;
    }
    let (w, h) = (g.w, g.h);
    let wide = w + ways.len() * (w + GAP);
    let mut px = vec![[0.0; 4]; wide * h];
    let mut hole = vec![false; wide * h];
    let mut barred = vec![true; wide * h];
    for y in 0..h {
        let to = y * wide;
        px[to..to + w].copy_from_slice(&g.px[y * w..(y + 1) * w]);
        hole[to..to + w].copy_from_slice(&g.hole[y * w..(y + 1) * w]);
        for x in 0..w {
            barred[to + x] = g.barred.get(y * w + x).copied().unwrap_or(false);
        }
    }
    let free = |x: i64, y: i64| {
        let inside = x >= 0 && y >= 0 && x < w as i64 && y < h as i64;
        let i = y.max(0) as usize * w + x.max(0) as usize;
        inside && !g.hole[i] && !g.barred.get(i).copied().unwrap_or(false)
    };
    let c = (w as f32 / 2.0, h as f32 / 2.0);
    for (k, way) in ways.iter().enumerate() {
        let from = w + GAP + k * (w + GAP);
        let (sin, cos) = way.angle.to_radians().sin_cos();
        for y in 0..h {
            for x in 0..w {
                let (dx, dy) = (x as f32 + 0.5 - c.0, y as f32 + 0.5 - c.1);
                let dx = if way.mirror { -dx } else { dx };
                let (dx, dy) = (dx / way.scale, dy / way.scale);
                let (u, v) = (
                    c.0 + dx * cos + dy * sin - 0.5,
                    c.1 - dx * sin + dy * cos - 0.5,
                );
                let (x0, y0) = (u.floor(), v.floor());
                let (fx, fy) = (u - x0, v - y0);
                let (x0, y0) = (x0 as i64, y0 as i64);
                // Only pixels that may be copied take part.
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)];
                if !four.iter().all(|(a, b)| free(x0 + a, y0 + b)) {
                    continue;
                }
                let at = |a: i64, b: i64| g.px[(y0 + b) as usize * w + (x0 + a) as usize];
                let (a, b, d, e) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
                let value: P = std::array::from_fn(|i| {
                    let top = a[i] + (b[i] - a[i]) * fx;
                    top + (d[i] + (e[i] - d[i]) * fx - top) * fy
                });
                px[y * wide + from + x] = value;
                barred[y * wide + from + x] = false;
            }
        }
    }
    Grid {
        w: wide,
        h,
        px,
        busy: Vec::new(),
        hole,
        barred,
    }
}

/// The left part of a sheet again.
pub(super) fn first(g: &Grid, w: usize) -> Vec<P> {
    g.px.chunks_exact(g.w)
        .flat_map(|row| &row[..w])
        .copied()
        .collect()
}
