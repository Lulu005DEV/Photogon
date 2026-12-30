//! The picture the inpainter works on: premultiplied pixels and a hole mask.

pub(super) type P = [f32; 4];

pub(super) struct Grid {
    pub w: usize,
    pub h: usize,
    pub px: Vec<P>,
    pub hole: Vec<bool>,
    /// Pixels that are known but not to be copied. Empty when there are none.
    pub barred: Vec<bool>,
}

impl Grid {
    /// Half the size. A block that touches the hole is a hole, so a patch
    /// made of known pixels never contains a guess.
    pub fn half(&self) -> Self {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let mut px = vec![[0.0; 4]; w * h];
        let mut hole = vec![false; w * h];
        let mut barred = vec![false; self.barred.len().min(w * h)];
        for y in 0..h {
            for x in 0..w {
                let (mut sum, mut known, mut blocked) = ([0.0f32; 4], 0.0f32, false);
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((2 * x + dx).min(self.w - 1), (2 * y + dy).min(self.h - 1));
                    let i = sy * self.w + sx;
                    blocked |= self.hole[i];
                    if let (Some(to), Some(true)) = (barred.get_mut(y * w + x), self.barred.get(i))
                    {
                        *to = true;
                    }
                    if !self.hole[i] {
                        known += 1.0;
                        for (total, v) in sum.iter_mut().zip(self.px[i]) {
                            *total += v;
                        }
                    }
                }
                hole[y * w + x] = blocked;
                px[y * w + x] = sum.map(|v| v / known.max(1.0));
            }
        }
        Self {
            w,
            h,
            px,
            hole,
            barred,
        }
    }

    /// Fills this grid's hole from a half-size copy, smoothly.
    pub fn take_from(&mut self, coarse: &Self) {
        for i in (0..self.w * self.h).filter(|&i| self.hole[i]) {
            let (x, y) = ((i % self.w) as f32, (i / self.w) as f32);
            let (u, v) = ((x + 0.5) / 2.0 - 0.5, (y + 0.5) / 2.0 - 0.5);
            let (x0, y0) = (u.floor().max(0.0), v.floor().max(0.0));
            let (fx, fy) = ((u - x0).clamp(0.0, 1.0), (v - y0).clamp(0.0, 1.0));
            let at = |dx: f32, dy: f32| {
                let cx = ((x0 + dx) as usize).min(coarse.w - 1);
                let cy = ((y0 + dy) as usize).min(coarse.h - 1);
                coarse.px[cy * coarse.w + cx]
            };
            let (a, b, c, d) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0), at(1.0, 1.0));
            for k in 0..4 {
                let top = a[k] + (b[k] - a[k]) * fx;
                let bottom = c[k] + (d[k] - c[k]) * fx;
                self.px[i][k] = top + (bottom - top) * fy;
            }
        }
    }

    /// A smooth guess for the hole: each hole pixel drifts to the average of
    /// its neighbours, with the known pixels held fixed.
    pub fn diffuse(&mut self) {
        let free: Vec<usize> = (0..self.w * self.h).filter(|&i| self.hole[i]).collect();
        let known: Vec<P> = self
            .px
            .iter()
            .zip(&self.hole)
            .filter(|p| !p.1)
            .map(|p| *p.0)
            .collect();
        let mut mean = [0.0f32; 4];
        for p in &known {
            for k in 0..4 {
                mean[k] += p[k] / known.len().max(1) as f32;
            }
        }
        for &i in &free {
            self.px[i] = mean;
        }
        let rounds = (self.w + self.h).clamp(40, 400);
        for _ in 0..rounds {
            for &i in &free {
                let (x, y) = (i % self.w, i / self.w);
                let near = [
                    (x > 0).then(|| i - 1),
                    (x + 1 < self.w).then(|| i + 1),
                    (y > 0).then(|| i - self.w),
                    (y + 1 < self.h).then(|| i + self.w),
                ];
                let (mut sum, mut n) = ([0.0f32; 4], 0.0f32);
                for j in near.into_iter().flatten() {
                    n += 1.0;
                    for (total, v) in sum.iter_mut().zip(self.px[j]) {
                        *total += v;
                    }
                }
                for (v, total) in self.px[i].iter_mut().zip(sum) {
                    *v += 1.5 * (total / n.max(1.0) - *v);
                }
            }
        }
    }

    /// Width and height of the box around the hole.
    pub fn hole_size(&self) -> (usize, usize) {
        let (mut x0, mut y0, mut x1, mut y1) = (self.w, self.h, 0, 0);
        for i in (0..self.w * self.h).filter(|&i| self.hole[i]) {
            let (x, y) = (i % self.w, i / self.w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
        (x1.saturating_sub(x0), y1.saturating_sub(y0))
    }
}
