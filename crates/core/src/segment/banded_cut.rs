//! Cutting a picture in two along strong edges: roughly on a coarse grid
//! first, then exactly in a narrow band along the line that gave.

use super::maxflow::Graph;

/// How strongly neighbors of like color hold together.
const HOLD: f64 = 12.0;
/// The first cut is made on a grid of at most this many cells a side.
const COARSE: usize = 160;

/// For each pixel what it costs to call it background, and to call it object.
pub(super) type Costs = Vec<(f64, f64)>;

/// A picture small enough to cut.
pub(super) struct Field {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f32; 3]>,
    pub costs: Costs,
}

fn links(w: usize, h: usize) -> impl Iterator<Item = (usize, usize, bool)> {
    let steps = [(1i64, 0i64), (0, 1), (1, 1), (-1, 1)];
    (0..w * h).flat_map(move |i| {
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        steps.into_iter().filter_map(move |(dx, dy)| {
            let (nx, ny) = (x + dx, y + dy);
            let inside = nx >= 0 && nx < w as i64 && ny < h as i64;
            inside.then(|| (i, (ny * w as i64 + nx) as usize, dx != 0 && dy != 0))
        })
    })
}

impl Field {
    /// The cut. Pixels that are `known` already only pull at their neighbors.
    fn cut(&self, known: &[Option<bool>]) -> Vec<bool> {
        let apart = |a: usize, b: usize| -> f64 {
            let d = |c: usize| f64::from((self.px[a][c] - self.px[b][c]) * 255.0).powi(2);
            d(0) + d(1) + d(2)
        };
        let (mut sum, mut count) = (0.0, 0.0f64);
        for (a, b, _) in links(self.w, self.h) {
            sum += apart(a, b);
            count += 1.0;
        }
        let beta = 1.0 / (2.0 * (sum / count.max(1.0)).max(1.0));
        let mut costs = self.costs.clone();
        let mut node = vec![usize::MAX; known.len()];
        let open: Vec<usize> = (0..known.len()).filter(|&i| known[i].is_none()).collect();
        for (n, &i) in open.iter().enumerate() {
            node[i] = n;
        }
        let (s, t) = (open.len(), open.len() + 1);
        let mut graph = Graph::new(open.len() + 2);
        for (a, b, slant) in links(self.w, self.h) {
            let length = if slant {
                std::f64::consts::FRAC_1_SQRT_2
            } else {
                1.0
            };
            let hold = HOLD * length * (-beta * apart(a, b)).exp();
            match (known[a], known[b]) {
                (None, None) => graph.add_edge(node[a], node[b], hold, hold),
                (None, Some(object)) | (Some(object), None) => {
                    let i = if known[a].is_none() { a } else { b };
                    let side = &mut costs[i];
                    if object {
                        side.0 += hold;
                    } else {
                        side.1 += hold;
                    }
                }
                _ => {}
            }
        }
        for (n, &i) in open.iter().enumerate() {
            graph.add_edge(s, n, costs[i].0, 0.0);
            graph.add_edge(n, t, costs[i].1, 0.0);
        }
        graph.max_flow(s, t);
        let side = graph.source_side(s);
        let of = |i: usize| known[i].unwrap_or_else(|| side[node[i]]);
        (0..known.len()).map(of).collect()
    }

    /// The same picture on cells of `k` pixels.
    fn coarse(&self, k: usize) -> Self {
        let (w, h) = (self.w.div_ceil(k), self.h.div_ceil(k));
        let (mut px, mut costs) = (vec![[0.0; 3]; w * h], vec![(0.0, 0.0); w * h]);
        let mut count = vec![0.0f32; w * h];
        for i in 0..self.px.len() {
            let cell = i / self.w / k * w + i % self.w / k;
            count[cell] += 1.0;
            (0..3).for_each(|c| px[cell][c] += self.px[i][c]);
            costs[cell].0 += self.costs[i].0;
            costs[cell].1 += self.costs[i].1;
        }
        for (i, n) in count.iter().enumerate() {
            px[i] = px[i].map(|v| v / n);
            // An area grows faster than the line around it.
            let by = k as f64 / f64::from(*n);
            costs[i] = (costs[i].0 * by, costs[i].1 * by);
        }
        Self { w, h, px, costs }
    }

    /// First roughly, then exactly along the line that gave.
    pub fn cut_in_two_steps(&self) -> Vec<bool> {
        let k = self.w.max(self.h).div_ceil(COARSE);
        if k <= 1 {
            return self.cut(&vec![None; self.px.len()]);
        }
        let small = self.coarse(k);
        let rough = small.cut(&vec![None; small.px.len()]);
        let settled = |cell: usize| {
            let (x, y) = (cell % small.w, cell / small.w);
            let ys = y.saturating_sub(1)..(y + 2).min(small.h);
            let mut around = ys.flat_map(|y| {
                let xs = x.saturating_sub(1)..(x + 2).min(small.w);
                xs.map(move |x| y * small.w + x)
            });
            around
                .all(|i| rough[i] == rough[cell])
                .then_some(rough[cell])
        };
        let settled: Vec<Option<bool>> = (0..rough.len()).map(settled).collect();
        let cell = |i: usize| i / self.w / k * small.w + i % self.w / k;
        let known: Vec<_> = (0..self.px.len()).map(|i| settled[cell(i)]).collect();
        self.cut(&known)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_follows_the_edge_though_the_costs_are_vague() {
        // Dark left of 211 and light right of it. The costs only know the ends.
        let (w, h) = (400, 60);
        let side = |i: usize| i % w;
        let field = Field {
            w,
            h,
            px: (0..w * h)
                .map(|i| if side(i) < 211 { [0.2; 3] } else { [0.8; 3] })
                .collect(),
            costs: (0..w * h)
                .map(|i| match side(i) {
                    0..40 => (9.0, 0.0),
                    360.. => (0.0, 9.0),
                    _ => (0.0, 0.0),
                })
                .collect(),
        };
        let cut = field.cut_in_two_steps();
        assert!((0..w * h).all(|i| cut[i] == (side(i) < 211)));
    }
}
