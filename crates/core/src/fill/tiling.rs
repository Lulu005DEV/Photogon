//! Reading a repeating tile between its pixels: smoothly when it is drawn
//! larger or turned, averaged when it is drawn smaller. How Photoshop does it
//! was worked out from pictures by the psd-tools project (MIT).

use super::Pattern;
use crate::depth::Px;

/// Running total of the cubic kernel the enlarging filter is made of.
fn area(t: f64) -> f64 {
    let u = t.abs().min(2.0);
    let near = ((u / 4.0 - 2.0 / 3.0) * u * u + 1.0) * u;
    let far = (((-u / 4.0 + 5.0 / 3.0) * u - 4.0) * u + 4.0) * u - 5.0 / 6.0;
    (if u < 1.0 { near } else { far }).copysign(t)
}

/// How much a pixel `x` away counts: a cubic curve averaged over one pixel.
/// (The curve was fitted to Photoshop's pictures by psd-tools, MIT.)
fn weight(x: f64) -> f64 {
    area(x + 0.5) - area(x - 0.5)
}

type Sum = [f64; 4];

fn add(sum: &mut Sum, px: Px, by: f64) {
    let a = f64::from(px[3]) * by;
    for i in 0..3 {
        sum[i] += f64::from(px[i]) * a;
    }
    sum[3] += a;
}

fn done(sum: Sum, total: f64) -> Px {
    let a = sum[3];
    if a <= 1e-6 || total <= 0.0 {
        return [0.0; 4];
    }
    let c = |i: usize| ((sum[i] / a) as f32).clamp(0.0, 1.0);
    [c(0), c(1), c(2), ((a / total) as f32).clamp(0.0, 1.0)]
}

/// An upright tile drawn at another size: averaged in blocks until it is less
/// than twice too big, and then read in straight lines between the blocks.
pub struct Upright {
    w: usize,
    h: usize,
    /// Tile pixels to a block, along each side.
    block: usize,
    /// Colour times alpha, and alpha.
    blocks: Vec<Px>,
}

impl Upright {
    pub fn new(tile: &Pattern, scale: f64) -> Self {
        let mut block = 1usize;
        while scale * block as f64 * 2.0 <= 1.0 + 1e-9 && block < 1 << 12 {
            block *= 2;
        }
        // Blocks need not fit a tile, so they repeat only after several.
        let period = |size: u32| {
            let (size, mut a, mut b) = (size as usize, size as usize, block);
            while b > 0 {
                (a, b) = (b, a % b);
            }
            size / a
        };
        let (w, h) = (period(tile.w), period(tile.h));
        let side = block as i64;
        let count = (side * side) as f32;
        let mean = |i: usize| {
            let (x, y) = ((i % w) as i64 * side, (i / w) as i64 * side);
            let mut sum = [0.0f32; 4];
            for (dy, dx) in (0..side).flat_map(|dy| (0..side).map(move |dx| (dy, dx))) {
                let p = tile.at(x + dx, y + dy);
                (0..3).for_each(|c| sum[c] += p[c] * p[3]);
                sum[3] += p[3];
            }
            sum.map(|v| v / count)
        };
        Self {
            w,
            h,
            block,
            blocks: (0..w * h).map(mean).collect(),
        }
    }

    /// The pixel at (`x`, `y`), in tile pixels from the tile's corner.
    pub fn at(&self, x: f64, y: f64) -> Px {
        let (x, y) = (x / self.block as f64, y / self.block as f64);
        let (i, j) = (x.floor(), y.floor());
        let (u, v) = ((x - i) as f32, (y - j) as f32);
        let get = |di: i64, dj: i64| {
            let x = (i as i64 + di).rem_euclid(self.w as i64) as usize;
            let y = (j as i64 + dj).rem_euclid(self.h as i64) as usize;
            self.blocks[y * self.w + x]
        };
        let [a, b, c, d] = [get(0, 0), get(1, 0), get(0, 1), get(1, 1)];
        let sum: Px = std::array::from_fn(|k| {
            let (top, low) = (a[k] + (b[k] - a[k]) * u, c[k] + (d[k] - c[k]) * u);
            top + (low - top) * v
        });
        if sum[3] <= 1e-6 {
            return [0.0; 4];
        }
        [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3], sum[3]]
    }
}

/// The tile around the point (`x`, `y`), measured in its own pixels.
/// `wide` is how many of them one pixel of the canvas covers.
pub fn sample(tile: &Pattern, x: f64, y: f64, wide: f64) -> Px {
    let mut sum = [0.0; 4];
    let mut total = 0.0;
    if wide > 1.0 {
        // Average what the canvas pixel covers, parts of pixels included.
        let (left, top) = (x - wide / 2.0, y - wide / 2.0);
        let share = |from: f64, i: i64| {
            let (a, b) = (from.max(i as f64), (from + wide).min((i + 1) as f64));
            (b - a).max(0.0)
        };
        for j in top.floor() as i64..(top + wide).ceil() as i64 {
            for i in left.floor() as i64..(left + wide).ceil() as i64 {
                let w = share(left, i) * share(top, j);
                add(&mut sum, tile.at(i, j), w);
                total += w;
            }
        }
        return done(sum, total);
    }
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    // The filter does not look across into the next tile.
    let own = |at: i64, size: u32| {
        let first = at.div_euclid(i64::from(size)) * i64::from(size);
        move |i: i64| i.clamp(first, first + i64::from(size) - 1)
    };
    let (column, line) = (own(i, tile.w), own(j, tile.h));
    for dj in -2..=2 {
        let down = weight(y - ((j + dj) as f64 + 0.5));
        for di in -2..=2 {
            let w = down * weight(x - ((i + di) as f64 + 0.5));
            add(&mut sum, tile.at(column(i + di), line(j + dj)), w);
            total += w;
        }
    }
    done(sum, total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_adds_up_to_one_and_keeps_a_flat_tile_flat() {
        for x in [0.0, 0.2, 0.5, 0.9] {
            let all: f64 = (-3..=3).map(|i| weight(x - f64::from(i))).sum();
            assert!((all - 1.0).abs() < 1e-9, "{x} {all}");
        }
        let Some(flat) = Pattern::new(1, "f", 3, 3, vec![[100, 50, 25, 255]; 9]) else {
            panic!("a tile");
        };
        for wide in [0.3, 1.0, 2.7] {
            let p = sample(&flat, 1.3, 0.2, wide);
            assert!((p[0] - 100.0 / 255.0).abs() < 1e-4 && p[3] > 0.999, "{p:?}");
        }
    }
}
