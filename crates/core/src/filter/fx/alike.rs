//! Averages over a square in which neighbors count by how alike they are (a
//! bilateral filter without its fall-off by distance), a whole row at a time.

use rayon::prelude::*;

/// Planes with their edges repeated `reach` times all around.
struct Wide {
    data: Vec<f32>,
    row: usize,
    reach: usize,
}

impl Wide {
    fn of(plane: &[f32], w: usize, h: usize, reach: usize) -> Self {
        let row = w + 2 * reach;
        let mut data = vec![0.0; row * (h + 2 * reach)];
        data.par_chunks_mut(row).enumerate().for_each(|(y, out)| {
            let y = y.saturating_sub(reach).min(h - 1);
            let from = &plane[y * w..(y + 1) * w];
            out[..reach].fill(from[0]);
            out[reach..reach + w].copy_from_slice(from);
            out[reach + w..].fill(from[w - 1]);
        });
        Self { data, row, reach }
    }

    /// The row `y`, `w` long, seen from `dx`, `dy` further on.
    fn seen(&self, (y, w): (usize, usize), (dx, dy): (isize, isize)) -> &[f32] {
        let up = (y + self.reach).wrapping_add_signed(dy);
        let start = up * self.row + self.reach.wrapping_add_signed(dx);
        &self.data[start..start + w]
    }
}

/// e to the power -x, for x from 0: good to half a percent, and quick for
/// many numbers at once.
#[inline]
pub(super) fn fall(x: f32) -> f32 {
    let mut t = (1.0 - x / 64.0).max(0.0);
    for _ in 0..6 {
        t *= t;
    }
    t
}

/// Averages each of `planes`. `guide` are the planes whose differences count,
/// all together, against `sigma`.
pub(super) fn average(
    planes: &[&[f32]],
    guide: &[&[f32]],
    (w, h): (usize, usize),
    (reach, sigma): (usize, f32),
) -> Vec<Vec<f32>> {
    if w == 0 || h == 0 {
        return planes.iter().map(|p| p.to_vec()).collect();
    }
    let wide =
        |list: &[&[f32]]| -> Vec<Wide> { list.iter().map(|p| Wide::of(p, w, h, reach)).collect() };
    let (sources, guides) = (wide(planes), wide(guide));
    let by = 0.5 / (sigma * sigma);
    let r = reach as isize;
    let rows: Vec<Vec<f32>> = (0..h)
        .into_par_iter()
        .map(|y| {
            let mut far = vec![0.0f32; w];
            let mut weight = vec![0.0f32; w];
            // The sums of all planes, one after another.
            let mut sums = vec![0.0f32; w * sources.len()];
            for dy in -r..=r {
                for dx in -r..=r {
                    far.fill(0.0);
                    for g in &guides {
                        let (here, there) = (g.seen((y, w), (0, 0)), g.seen((y, w), (dx, dy)));
                        for ((f, a), b) in far.iter_mut().zip(here).zip(there) {
                            *f += (a - b) * (a - b);
                        }
                    }
                    for (f, all) in far.iter_mut().zip(&mut weight) {
                        *f = fall(*f * by);
                        *all += *f;
                    }
                    for (s, sum) in sources.iter().zip(sums.chunks_exact_mut(w)) {
                        let there = s.seen((y, w), (dx, dy));
                        for ((sum, v), k) in sum.iter_mut().zip(there).zip(&far) {
                            *sum += v * k;
                        }
                    }
                }
            }
            for sum in sums.chunks_exact_mut(w) {
                sum.iter_mut().zip(&weight).for_each(|(s, k)| *s /= k);
            }
            sums
        })
        .collect();
    let plane = |n: usize| {
        rows.iter()
            .flat_map(move |r| &r[n * w..(n + 1) * w])
            .copied()
    };
    (0..planes.len()).map(|n| plane(n).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quick_fall_is_close_to_the_true_one() {
        for i in 0..200 {
            let x = i as f32 / 10.0;
            assert!((fall(x) - (-x).exp()).abs() < 0.005, "{x}");
        }
    }

    #[test]
    fn it_smooths_a_side_and_keeps_the_edge() {
        let (w, h) = (24, 9);
        let value = |i: usize| {
            let grain = ((i * 7919) % 13) as f32 / 13.0 * 0.04;
            if i % w < 12 { 0.2 + grain } else { 0.8 + grain }
        };
        let plane: Vec<f32> = (0..w * h).map(value).collect();
        let out = average(&[&plane], &[&plane], (w, h), (3, 0.05));
        let row = &out[0][4 * w..5 * w];
        assert!(
            row[..12].iter().all(|v| (v - 0.22).abs() < 0.012),
            "{row:?}"
        );
        assert!(
            row[12..].iter().all(|v| (v - 0.82).abs() < 0.012),
            "{row:?}"
        );
    }
}
