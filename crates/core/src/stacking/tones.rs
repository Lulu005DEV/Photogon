//! Seamless Tones and Colors: where two pictures meet, both are changed to
//! the color between them, and the change fades out smoothly from there. It
//! is a factor and not a sum, because pictures of one scene differ most in
//! how long they were exposed.

use super::seams::around;
use super::small::{Cells, Small};

/// The logarithm of a factor for each cell of the grid.
pub(super) type Shift = Vec<[f32; 3]>;

/// Added before a factor is worked out or used, so that black stays calm.
pub(super) const LIFT: f32 = 0.02;

/// What each layer needs so that the seams between `used` disappear.
pub(super) fn even_out(layers: &[Small], used: &[u8], cells: &Cells) -> Vec<Option<Shift>> {
    let (w, h) = (cells.w, cells.h);
    let mut known = vec![vec![[0.0f32; 4]; cells.len()]; layers.len()];
    for i in 0..cells.len() {
        for j in around(i, w, h) {
            let (a, b) = (usize::from(used[i]), usize::from(used[j]));
            if a == b || a >= layers.len() || b >= layers.len() {
                continue;
            }
            for at in near(i, w, h) {
                let (one, two) = (&layers[a], &layers[b]);
                if one.solid[at] && two.solid[at] {
                    for (c, (x, y)) in one.color[at].iter().zip(two.color[at]).enumerate() {
                        let half = ((y + LIFT) / (x + LIFT)).ln() / 2.0;
                        known[a][i][c] += half;
                    }
                    known[a][i][3] += 1.0;
                }
            }
        }
    }
    known
        .into_iter()
        .map(|k| {
            let any = k.iter().any(|v| v[3] > 0.0);
            any.then(|| {
                spread(&k, w, h)
                    .iter()
                    .map(|v| [v[0], v[1], v[2]])
                    .collect()
            })
        })
        .collect()
}

/// The cells around `i`, up to two away, to average the noise out.
fn near(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = ((i % w) as isize, (i / w) as isize);
    (-2..=2).flat_map(move |dy| {
        (-2..=2).filter_map(move |dx| {
            let (nx, ny) = (x + dx, y + dy);
            let inside = nx >= 0 && ny >= 0 && nx < w as isize && ny < h as isize;
            inside.then(|| ny as usize * w + nx as usize)
        })
    })
}

/// Fills every cell from the few whose value is known (color times weight,
/// weight), smoothly: halves the grid until every cell knows something, then
/// goes back up and fills the gaps.
fn spread(known: &[[f32; 4]], w: usize, h: usize) -> Vec<[f32; 3]> {
    let own: Vec<[f32; 4]> = known
        .iter()
        .map(|k| {
            let n = k[3].max(1e-6);
            let weight = k[3].min(1.0);
            [
                k[0] / n * weight,
                k[1] / n * weight,
                k[2] / n * weight,
                weight,
            ]
        })
        .collect();
    if w <= 1 && h <= 1 {
        let k = own[0];
        let n = k[3].max(1e-6);
        return vec![[k[0] / n, k[1] / n, k[2] / n]];
    }
    let (sw, sh) = (w.div_ceil(2), h.div_ceil(2));
    let mut less = vec![[0.0f32; 4]; sw * sh];
    for (i, k) in own.iter().enumerate() {
        let to = &mut less[(i / w / 2) * sw + i % w / 2];
        for c in 0..4 {
            to[c] += k[c];
        }
    }
    let below = spread(&less, sw, sh);
    (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let smooth = between(&below, sw, sh, x, y);
            let k = own[i];
            std::array::from_fn(|c| k[c] + smooth[c] * (1.0 - k[3]))
        })
        .collect()
}

/// The value of the half-size grid at a cell of the full one.
fn between(small: &[[f32; 3]], w: usize, h: usize, x: usize, y: usize) -> [f32; 3] {
    let (fx, fy) = (x as f32 / 2.0 - 0.25, y as f32 / 2.0 - 0.25);
    let (x0, y0) = (fx.floor().max(0.0) as usize, fy.floor().max(0.0) as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (tx, ty) = ((fx - x0 as f32).max(0.0), (fy - y0 as f32).max(0.0));
    std::array::from_fn(|c| {
        let top = small[y0 * w + x0][c] * (1.0 - tx) + small[y0 * w + x1][c] * tx;
        let low = small[y1 * w + x0][c] * (1.0 - tx) + small[y1 * w + x1][c] * tx;
        top * (1.0 - ty) + low * ty
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_column_fills_the_whole_grid_smoothly() {
        let (w, h) = (64, 48);
        let mut known = vec![[0.0; 4]; w * h];
        for y in 0..h {
            known[y * w + 10] = [0.2, 0.0, -0.1, 1.0];
            known[y * w + 50] = [0.6, 0.0, -0.1, 1.0];
        }
        let full = spread(&known, w, h);
        let at = |x: usize| full[24 * w + x][0];
        assert!((at(10) - 0.2).abs() < 1e-3 && (at(50) - 0.6).abs() < 1e-3);
        assert!((0.3..0.5).contains(&at(30)), "{}", at(30));
        assert!(at(0) < 0.32 && at(63) > 0.48, "{} {}", at(0), at(63));
        for x in 1..w {
            assert!((at(x) - at(x - 1)).abs() < 0.09, "{x}");
        }
        assert!(full.iter().all(|v| (v[2] + 0.1).abs() < 1e-3));
    }
}
