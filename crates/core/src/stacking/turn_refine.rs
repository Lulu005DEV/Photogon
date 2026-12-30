//! Finding how a camera was turned: the first guess made better, step by step.

use super::model::times;
use super::turn::{Cameras, Shared, V3, about, turned, unit};

impl Cameras {
    /// How far apart the two ends of every pair are, in pixels.
    pub(super) fn misses(&self, shared: &[Shared]) -> Vec<V3> {
        let mut out = Vec::new();
        for s in shared {
            let (Some(a), Some(b)) = (&self.turns[s.a], &self.turns[s.b]) else {
                continue;
            };
            for (p, q) in &s.pairs {
                let (u, v) = (turned(a, self.ray(*p)), turned(b, self.ray(*q)));
                out.push(std::array::from_fn(|i| (u[i] - v[i]) * self.focal));
            }
        }
        out
    }

    pub(super) fn changed(&self, by: &[f64], free: &[usize], bends: bool) -> Self {
        let mut out = Self {
            focal: self.focal * (1.0 + by[0]),
            turns: self.turns.clone(),
            bend: self.bend + if bends { by[1] } else { 0.0 },
            half: self.half,
        };
        for (k, i) in free.iter().enumerate() {
            let w = [by[2 + 3 * k], by[3 + 3 * k], by[4 + 3 * k]];
            if let Some(t) = &self.turns[*i] {
                out.turns[*i] = Some(times(&about(w), t));
            }
        }
        out
    }

    /// Moves everything a little until the pairs fit as well as they can
    /// (Gauss-Newton with a brake).
    pub(super) fn refine(&mut self, shared: &[Shared], first: usize, bends: bool) {
        let free: Vec<usize> = (0..self.turns.len())
            .filter(|i| *i != first && self.turns[*i].is_some())
            .collect();
        let n = 2 + 3 * free.len();
        let cost = |m: &[V3]| -> f64 {
            // Pairs that are far off count for less.
            m.iter()
                .map(|v| (1.0 + (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) / 9.0).ln())
                .sum()
        };
        let mut brake = 1e-3;
        let mut now = self.misses(shared);
        for _ in 0..25 {
            let step = 1e-6;
            let slopes: Vec<Vec<V3>> = (0..n)
                .map(|k| {
                    let mut by = vec![0.0; n];
                    by[k] = step;
                    self.changed(&by, &free, bends).misses(shared)
                })
                .collect();
            let weight = |v: &V3| 1.0 / (1.0 + (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) / 9.0);
            let slope = |k: usize, i: usize, c: usize| (slopes[k][i][c] - now[i][c]) / step;
            let mut a = vec![vec![0.0; n]; n];
            let mut b = vec![0.0; n];
            for (i, off) in now.iter().enumerate() {
                let w = weight(off);
                for (c, off) in off.iter().enumerate() {
                    let row: Vec<f64> = (0..n).map(|k| slope(k, i, c)).collect();
                    for p in (0..n).filter(|p| row[*p] != 0.0) {
                        b[p] -= w * row[p] * off;
                        for q in (0..n).filter(|q| row[*q] != 0.0) {
                            a[p][q] += w * row[p] * row[q];
                        }
                    }
                }
            }
            for (p, row) in a.iter_mut().enumerate() {
                row[p] += row[p] * brake + 1e-9;
            }
            let Some(by) = super::solving::solved(a, b) else {
                return;
            };
            let next = self.changed(&by, &free, bends);
            let there = next.misses(shared);
            if next.focal > 0.0 && cost(&there) < cost(&now) {
                let gain = cost(&now) - cost(&there);
                (*self, now) = (next, there);
                brake = (brake * 0.3f64).max(1e-9);
                if gain < 1e-6 {
                    return;
                }
            } else {
                brake *= 10.0;
                if brake > 1e6 {
                    return;
                }
            }
        }
    }

    /// Turns the whole so that the horizon is level and the middle ahead.
    pub fn level(&mut self) {
        let sides: Vec<V3> = self
            .turns
            .iter()
            .flatten()
            .map(|t| turned(t, [1.0, 0.0, 0.0]))
            .collect();
        let sum = |f: V3| {
            let all = self.turns.iter().flatten().map(|t| turned(t, f));
            all.fold([0.0; 3], |a, v| std::array::from_fn(|i| a[i] + v[i]))
        };
        let (down, ahead) = (unit(sum([0.0, 1.0, 0.0])), unit(sum([0.0, 0.0, 1.0])));
        // What is most upright to the sides of all pictures, begun from their
        // own upright.
        let mut up = down;
        for _ in 0..200 {
            let mut pull = [0.0; 3];
            for s in &sides {
                let d = s[0] * up[0] + s[1] * up[1] + s[2] * up[2];
                (0..3).for_each(|i| pull[i] += d * s[i]);
            }
            let by = 0.5 / sides.len().max(1) as f64;
            up = unit(std::array::from_fn(|i| up[i] - pull[i] * by));
        }
        let along = ahead[0] * up[0] + ahead[1] * up[1] + ahead[2] * up[2];
        let z = unit(std::array::from_fn(|i| ahead[i] - along * up[i]));
        let x = [
            up[1] * z[2] - up[2] * z[1],
            up[2] * z[0] - up[0] * z[2],
            up[0] * z[1] - up[1] * z[0],
        ];
        let to = [x, up, z];
        for t in self.turns.iter_mut().flatten() {
            *t = times(&to, t);
        }
    }
}
