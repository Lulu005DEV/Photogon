//! Averages over areas of a plane of numbers, and the split into a smooth
//! base and what lies on it that keeps edges (guided filter, He and others).

use rayon::prelude::*;

#[derive(Clone)]
pub struct Field {
    pub w: usize,
    pub h: usize,
    pub v: Vec<f32>,
}

impl Field {
    pub fn new(w: usize, h: usize, v: Vec<f32>) -> Self {
        debug_assert_eq!(v.len(), w * h);
        Self { w, h, v }
    }

    pub fn from(w: usize, h: usize, f: impl Fn(usize) -> f32 + Sync + Send) -> Self {
        Self::new(w, h, (0..w * h).into_par_iter().map(f).collect())
    }

    /// Between the points, at 0 to 1 across and down.
    pub fn at(&self, u: f32, v: f32) -> f32 {
        let x = (u * self.w as f32 - 0.5).clamp(0.0, self.w as f32 - 1.0);
        let y = (v * self.h as f32 - 0.5).clamp(0.0, self.h as f32 - 1.0);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let g = |x: usize, y: usize| self.v[y * self.w + x];
        let top = g(x0, y0) + (g(x1, y0) - g(x0, y0)) * fx;
        let low = g(x0, y1) + (g(x1, y1) - g(x0, y1)) * fx;
        top + (low - top) * fy
    }

    fn turned(&self) -> Self {
        let (w, h) = (self.w, self.h);
        let mut v = vec![0.0; w * h];
        v.par_chunks_mut(h).enumerate().for_each(|(x, col)| {
            for (y, out) in col.iter_mut().enumerate() {
                *out = self.v[y * w + x];
            }
        });
        Self::new(h, w, v)
    }

    fn rows(&mut self, r: usize) {
        let w = self.w;
        self.v.par_chunks_mut(w).for_each(|row| {
            let from = row.to_vec();
            let end = w - 1;
            let mut sum: f32 = (0..=2 * r)
                .map(|i| from[i.saturating_sub(r).min(end)])
                .sum();
            let by = 1.0 / (2 * r + 1) as f32;
            for (x, out) in row.iter_mut().enumerate() {
                *out = sum * by;
                sum += from[(x + r + 1).min(end)] - from[x.saturating_sub(r)];
            }
        });
    }

    /// The mean of a square reaching `r` each way.
    pub fn mean(&self, r: usize) -> Self {
        if r == 0 {
            return self.clone();
        }
        let mut out = self.clone();
        out.rows(r);
        let mut turned = out.turned();
        turned.rows(r);
        turned.turned()
    }

    /// A soft blur: three means one after another.
    pub fn blur(&self, sigma: f32) -> Self {
        if sigma < 0.8 {
            return self.small(sigma);
        }
        let r = ((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() - 1.0) / 2.0;
        let (low, high) = (r.floor(), r.ceil());
        let first = self.mean(low.max(1.0) as usize);
        first
            .mean(high as usize)
            .mean(if r - low > 0.5 { high } else { low.max(1.0) } as usize)
    }

    fn small(&self, sigma: f32) -> Self {
        let side = (-0.5 / (sigma * sigma).max(1e-3)).exp();
        let (a, b) = (side / (1.0 + 2.0 * side), 1.0 / (1.0 + 2.0 * side));
        let across = |f: &Self| {
            let w = f.w;
            Self::from(w, f.h, |i| {
                let x = i % w;
                let (l, r) = (
                    if x > 0 { i - 1 } else { i },
                    if x + 1 < w { i + 1 } else { i },
                );
                a * (f.v[l] + f.v[r]) + b * f.v[i]
            })
        };
        across(&across(self).turned()).turned()
    }

    /// The least value of a square.
    pub fn least(&self, r: usize) -> Self {
        let rows = |f: &Self| {
            let w = f.w;
            Self::from(w, f.h, |i| {
                let (x, y) = (i % w, i / w);
                let row = &f.v[y * w..(y + 1) * w];
                let part = &row[x.saturating_sub(r)..(x + r + 1).min(w)];
                part.iter().copied().fold(f32::MAX, f32::min)
            })
        };
        rows(&rows(self).turned()).turned()
    }

    /// `f(self, other)` for each point.
    pub fn with(&self, other: &Self, f: impl Fn(f32, f32) -> f32 + Sync + Send) -> Self {
        Self::from(self.w, self.h, |i| f(self.v[i], other.v[i]))
    }
}

/// `of` is close to `a` times the guide plus `b` around each point.
#[derive(Clone)]
pub struct Fit {
    a: Field,
    b: Field,
}

impl Fit {
    pub fn new(guide: &Field, of: &Field, r: usize, eps: f32) -> Self {
        let (mg, mo) = (guide.mean(r), of.mean(r));
        let (gg, go) = (
            guide.with(guide, |a, b| a * b).mean(r),
            guide.with(of, |a, b| a * b).mean(r),
        );
        let a = Field::from(guide.w, guide.h, |i| {
            let m = mg.v[i];
            (go.v[i] - m * mo.v[i]) / (gg.v[i] - m * m + eps)
        });
        let b = Field::from(guide.w, guide.h, |i| mo.v[i] - a.v[i] * mg.v[i]);
        Self {
            a: a.mean(r),
            b: b.mean(r),
        }
    }

    /// At 0 to 1 across and down, where the guide is `g`.
    pub fn at(&self, u: f32, v: f32, g: f32) -> f32 {
        self.a.at(u, v) * g + self.b.at(u, v)
    }

    /// The same at each point of a guide of the same size.
    pub fn on(&self, guide: &Field) -> Field {
        Field::from(guide.w, guide.h, |i| self.a.v[i] * guide.v[i] + self.b.v[i])
    }
}
