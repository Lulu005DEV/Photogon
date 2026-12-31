//! Evening out steps over an area of any size and shape. Neighbors are tied to
//! each other by a wanted step, each more or less firmly. One pixel after the
//! other only settles what is close by, so the same is also done for ever
//! larger blocks of pixels (multigrid, by aggregation).

use super::grid::P;

/// No neighbor.
const NOBODY: u32 = u32::MAX;
const CYCLES: usize = 8;
/// Passes over the pixels before and after each larger step.
const PASSES: usize = 3;

/// The pixels or blocks of one size.
struct Level {
    near: Vec<[(u32, f32); 4]>,
    /// How firmly each is held where it is.
    held: Vec<f32>,
    /// The block of the next size that each is part of, and how many of them.
    part: Vec<u32>,
    blocks: usize,
}

impl Level {
    fn settle(&self, x: &mut [P], want: &[P], back: bool) {
        let n = x.len();
        for k in 0..n {
            let i = if back { n - 1 - k } else { k };
            let (mut sum, mut all) = (want[i], self.held[i]);
            for (j, much) in self.near[i].iter().filter(|l| l.0 != NOBODY) {
                (0..4).for_each(|c| sum[c] += x[*j as usize][c] * much);
                all += much;
            }
            if all > 0.0 {
                x[i] = sum.map(|v| v / all);
            }
        }
    }

    /// What is still missing at `i`.
    fn missing(&self, x: &[P], want: &[P], i: usize) -> P {
        let mut left: P = std::array::from_fn(|c| want[i][c] - self.held[i] * x[i][c]);
        for (j, much) in self.near[i].iter().filter(|l| l.0 != NOBODY) {
            (0..4).for_each(|c| left[c] += much * (x[*j as usize][c] - x[i][c]));
        }
        left
    }

    fn next(&self) -> Self {
        let mut near = vec![[(NOBODY, 0.0); 4]; self.blocks];
        let mut held = vec![0.0; self.blocks];
        for (i, links) in self.near.iter().enumerate() {
            let from = self.part[i];
            held[from as usize] += self.held[i];
            for (j, much) in links.iter().filter(|l| l.0 != NOBODY) {
                let to = self.part[*j as usize];
                if to == from {
                    continue;
                }
                let slot = near[from as usize]
                    .iter_mut()
                    .find(|l| l.0 == to || l.0 == NOBODY);
                if let Some(l) = slot {
                    *l = (to, l.1 + much);
                }
            }
        }
        Self {
            near,
            held,
            part: Vec::new(),
            blocks: 0,
        }
    }
}

fn cycle(levels: &[Level], x: &mut [P], want: &[P]) {
    let Some((level, rest)) = levels.split_first() else {
        return;
    };
    if rest.is_empty() {
        (0..60).for_each(|n| level.settle(x, want, n % 2 == 1));
        return;
    }
    (0..PASSES).for_each(|n| level.settle(x, want, n % 2 == 1));
    let left: Vec<P> = (0..x.len()).map(|i| level.missing(x, want, i)).collect();
    let mut more = vec![[0.0f32; 4]; level.blocks];
    for (l, part) in left.iter().zip(&level.part) {
        (0..4).for_each(|c| more[*part as usize][c] += l[c]);
    }
    let mut by = vec![[0.0f32; 4]; level.blocks];
    (0..2).for_each(|_| cycle(rest, &mut by, &more));
    let by: Vec<P> = level.part.iter().map(|p| by[*p as usize]).collect();
    // A block moves as one, which is too stiff. How much further it should go
    // is what leaves the least to do.
    let none = vec![[0.0f32; 4]; x.len()];
    let (mut gain, mut cost) = (0.0f64, 0.0f64);
    for (i, b) in by.iter().enumerate() {
        let back = level.missing(&by, &none, i);
        for c in 0..4 {
            gain += f64::from(left[i][c] * b[c]);
            cost -= f64::from(back[c] * b[c]);
        }
    }
    let further = if cost > 0.0 {
        (gain / cost) as f32
    } else {
        0.0
    };
    for (v, b) in x.iter_mut().zip(&by) {
        (0..4).for_each(|c| v[c] += b[c] * further);
    }
    (0..PASSES).for_each(|n| level.settle(x, want, n % 2 == 0));
}

/// One pixel of the area: where it is, how firmly it is held where it is and
/// what it wants in all, and the ties to the others.
pub(super) struct Tied {
    pub at: (u32, u32),
    pub held: f32,
    pub want: P,
    /// Places in the list, and how firm each tie is.
    pub near: [(u32, f32); 4],
}

pub(super) const ALONE: [(u32, f32); 4] = [(NOBODY, 0.0); 4];

/// How far each pixel has to move.
pub(super) fn evened(pixels: Vec<Tied>) -> Vec<P> {
    let mut at: Vec<(u32, u32)> = pixels.iter().map(|p| p.at).collect();
    let want: Vec<P> = pixels.iter().map(|p| p.want).collect();
    let mut levels = vec![Level {
        near: pixels.iter().map(|p| p.near).collect(),
        held: pixels.iter().map(|p| p.held).collect(),
        part: Vec::new(),
        blocks: 0,
    }];
    while at.len() > 12 {
        let mut places = std::collections::HashMap::new();
        let mut larger = Vec::new();
        let part = at.iter().map(|(x, y)| {
            let cell = (x / 2, y / 2);
            *places.entry(cell).or_insert_with(|| {
                larger.push(cell);
                larger.len() as u32 - 1
            })
        });
        let part: Vec<u32> = part.collect();
        let Some(last) = levels.last_mut() else { break };
        (last.part, last.blocks) = (part, larger.len());
        let next = last.next();
        levels.push(next);
        if larger.len() == at.len() {
            break;
        }
        at = larger;
    }
    let mut x = vec![[0.0f32; 4]; want.len()];
    (0..CYCLES).for_each(|_| cycle(&levels, &mut x, &want));
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_area_meets_both_of_its_sides() {
        // 200 x 200: tied to 0 on the left and to 1 on the right.
        let n = 200u32;
        let pixel = |i: u32| {
            let (x, y) = (i % n, i / n);
            let mut near = ALONE;
            let tie = |on: bool, j: u32| if on { (j, 1.0) } else { (NOBODY, 0.0) };
            near[0] = tie(x > 0, i.wrapping_sub(1));
            near[1] = tie(x + 1 < n, i + 1);
            near[2] = tie(y > 0, i.wrapping_sub(n));
            near[3] = tie(y + 1 < n, i + n);
            let side = x == 0 || x + 1 == n;
            Tied {
                at: (x, y),
                held: if side { 1.0 } else { 0.0 },
                want: if x + 1 == n { [1.0; 4] } else { [0.0; 4] },
                near,
            }
        };
        let out = evened((0..n * n).map(pixel).collect());
        for (x, y) in [(20, 100), (100, 10), (100, 100), (180, 190)] {
            let is = out[(y * n + x) as usize][0];
            let should = (x as f32 + 1.0) / 201.0;
            assert!((is - should).abs() < 0.02, "{is} for {should}");
        }
    }
}
