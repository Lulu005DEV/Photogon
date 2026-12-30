//! Light that was too bright for one or two of the three colors: what is
//! missing is worked out from the color that was not full, and from the
//! colors nearby.

use super::mosaic::Mosaic;

const CELL: usize = 24;

/// Red and blue against green, for each cell of the picture.
pub struct Ratios {
    w: usize,
    h: usize,
    v: Vec<[f32; 2]>,
}

impl Ratios {
    /// `None` when nothing is full.
    pub fn new(m: &Mosaic, balance: [f32; 3]) -> Option<Self> {
        let full = |v: f32| v >= 0.985;
        if !m.data.iter().any(|v| full(*v)) {
            return None;
        }
        let (w, h) = (m.width.div_ceil(CELL), m.height.div_ceil(CELL));
        let mut sum = vec![[0.0f32; 3]; w * h];
        let mut count = vec![[0u32; 3]; w * h];
        for y in 0..m.height {
            for x in 0..m.width {
                let cell = y / CELL * w + x / CELL;
                for k in 0..m.samples {
                    let c = if m.samples == 1 { m.color(x, y) } else { k };
                    let v = m.data[(y * m.width + x) * m.samples + k];
                    if !full(v) {
                        sum[cell][c] += v * balance[c];
                        count[cell][c] += 1;
                    }
                }
            }
        }
        let enough = (CELL * CELL / 12) as u32;
        let known: Vec<Option<[f32; 2]>> = sum
            .iter()
            .zip(&count)
            .map(|(s, n)| {
                let ok = n.iter().all(|n| *n >= enough) && s[1] > 0.0;
                let mean = |k: usize| s[k] / n[k].max(1) as f32;
                ok.then(|| [mean(0) / mean(1).max(1e-4), mean(2) / mean(1).max(1e-4)])
            })
            .collect();
        Some(Self {
            w,
            h,
            v: filled(known, w, h),
        })
    }

    fn at(&self, x: usize, y: usize) -> [f32; 2] {
        let fx = (x as f32 / CELL as f32 - 0.5).clamp(0.0, self.w as f32 - 1.0);
        let fy = (y as f32 / CELL as f32 - 0.5).clamp(0.0, self.h as f32 - 1.0);
        let (x0, y0) = (fx as usize, fy as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let g = |x: usize, y: usize| self.v[y * self.w + x];
        std::array::from_fn(|k| {
            let a = g(x0, y0)[k] + (g(x1, y0)[k] - g(x0, y0)[k]) * tx;
            let b = g(x0, y1)[k] + (g(x1, y1)[k] - g(x0, y1)[k]) * tx;
            a + (b - a) * ty
        })
    }

    /// `c` after white balance; `balance` is also how bright a full site gets.
    pub fn mend(&self, c: [f32; 3], balance: [f32; 3], x: usize, y: usize) -> [f32; 3] {
        let over: [f32; 3] =
            std::array::from_fn(|k| ((c[k] / balance[k] - 0.92) / 0.065).clamp(0.0, 1.0));
        if over == [0.0; 3] {
            return c;
        }
        let r = self.at(x, y);
        let ratio = [r[0], 1.0, r[1]];
        let free: f32 = over.iter().map(|o| 1.0 - o).sum();
        let top = balance.iter().copied().fold(1.0, f32::max);
        let guess = if free > 0.02 {
            let sum: f32 = (0..3)
                .map(|k| (1.0 - over[k]) * c[k] / ratio[k].max(0.05))
                .sum();
            sum / free
        } else {
            top
        };
        // With all three full, nothing is known but that it is bright: white.
        let white = (1.0 - free).clamp(0.0, 1.0);
        std::array::from_fn(|k| {
            let own = (guess * ratio[k]).clamp(c[k], top * 1.5);
            let own = c[k] + (own - c[k]) * over[k];
            own + (top.max(own) - own) * white
        })
    }
}

/// Cells that know nothing take the mean of their neighbors, again and again.
fn filled(mut known: Vec<Option<[f32; 2]>>, w: usize, h: usize) -> Vec<[f32; 2]> {
    for _ in 0..w.max(h) {
        if known.iter().all(Option::is_some) || known.iter().all(Option::is_none) {
            break;
        }
        let old = known.clone();
        for (i, slot) in known.iter_mut().enumerate().filter(|(_, s)| s.is_none()) {
            let (x, y) = (i % w, i / w);
            let near = (y.saturating_sub(1)..(y + 2).min(h))
                .flat_map(|y| (x.saturating_sub(1)..(x + 2).min(w)).map(move |x| y * w + x))
                .filter_map(|j| old[j]);
            let (mut sum, mut n) = ([0.0; 2], 0.0);
            for v in near {
                (sum[0], sum[1], n) = (sum[0] + v[0], sum[1] + v[1], n + 1.0);
            }
            if n > 0.0 {
                *slot = Some([sum[0] / n, sum[1] / n]);
            }
        }
    }
    known.into_iter().map(|v| v.unwrap_or([1.0; 2])).collect()
}
