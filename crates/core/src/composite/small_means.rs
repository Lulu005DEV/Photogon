//! Averages over squares of pixels, for the small copies of layers.

use crate::doc::Document;
use crate::geom::IRect;

/// Pixels on a side that are read at a time.
const BLOCK: i32 = 1024;

/// A small area in pieces of `BLOCK` large pixels a side.
pub fn blocks(area: IRect, level: u8) -> Vec<IRect> {
    let side = (BLOCK >> level).max(1);
    let mut out = Vec::new();
    for y in (area.y..area.bottom()).step_by(side as usize) {
        for x in (area.x..area.right()).step_by(side as usize) {
            out.push(IRect::new(x, y, side, side).intersect(area));
        }
    }
    out
}

/// What `read` has under every pixel of `small`, averaged by how solid it is.
/// Along the canvas' edge only what lies inside counts.
pub fn means<const N: usize>(
    small: IRect,
    level: u8,
    doc: &Document,
    read: impl Fn(IRect) -> Vec<[f32; N]>,
) -> Vec<[f32; N]> {
    let step = 1 << level;
    let large = IRect::new(
        small.x << level,
        small.y << level,
        small.w << level,
        small.h << level,
    );
    let px = read(large);
    if px.len() != large.area() {
        return vec![[0.0; N]; small.area()];
    }
    let canvas = doc.canvas();
    let mut out = Vec::with_capacity(small.area());
    for y in 0..small.h {
        for x in 0..small.w {
            let cell = IRect::new(large.x + x * step, large.y + y * step, step, step);
            let inside = cell.intersect(canvas);
            let cell = if inside.is_empty() { cell } else { inside };
            let (mut sum, mut cover) = ([0.0; N], 0.0);
            let from = (cell.x - large.x) as usize;
            for row in cell.y - large.y..cell.bottom() - large.y {
                let at = row as usize * large.w as usize + from;
                for p in &px[at..at + cell.w as usize] {
                    let a = p[3];
                    for (s, v) in sum.iter_mut().zip(p) {
                        *s += v * a;
                    }
                    cover += a;
                }
            }
            if cover > 0.0 {
                sum.iter_mut().for_each(|s| *s /= cover);
            }
            sum[3] = cover / cell.area() as f32;
            out.push(sum);
        }
    }
    out
}
