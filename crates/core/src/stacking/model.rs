//! The map from one picture to another, found from pairs of places of which
//! some are wrong (RANSAC).

use super::matching::Pair;

/// A 3 × 3 matrix for points in homogeneous coordinates.
pub(super) type Map3 = [[f64; 3]; 3];

pub(super) const SAME: Map3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// How freely a picture may be changed to fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Moved only.
    Shift,
    /// Moved, turned and scaled.
    Similar,
    /// Seen from another direction.
    Plane,
}

impl Kind {
    /// Pairs needed to work it out.
    fn needs(self) -> usize {
        match self {
            Self::Shift => 1,
            Self::Similar => 2,
            Self::Plane => 4,
        }
    }
}

pub(super) fn apply(m: &Map3, (x, y): (f64, f64)) -> (f64, f64) {
    let row = |r: &[f64; 3]| r[0] * x + r[1] * y + r[2];
    let w = row(&m[2]);
    let w = if w.abs() < 1e-12 { 1e-12 } else { w };
    (row(&m[0]) / w, row(&m[1]) / w)
}

pub(super) fn times(a: &Map3, b: &Map3) -> Map3 {
    let mut out = [[0.0; 3]; 3];
    for (r, row) in out.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    out
}

pub(super) fn inverse(m: &Map3) -> Option<Map3> {
    let minor = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1]
    };
    let det: f64 = (0..3).map(|c| m[0][c] * minor(0, c)).sum();
    if det.abs() < 1e-15 {
        return None;
    }
    let mut out = [[0.0; 3]; 3];
    for (r, row) in out.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = minor(c, r) / det;
        }
    }
    Some(out)
}

/// Gaussian elimination with the largest pivot.
fn solve<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> Option<[f64; N]> {
    for i in 0..N {
        let pivot = (i..N).max_by(|&p, &q| a[p][i].abs().total_cmp(&a[q][i].abs()))?;
        if a[pivot][i].abs() < 1e-12 {
            return None;
        }
        a.swap(i, pivot);
        b.swap(i, pivot);
        let (row, right) = (a[i], b[i]);
        for (r, line) in a.iter_mut().enumerate().filter(|(r, _)| *r != i) {
            let f = line[i] / row[i];
            for (v, p) in line.iter_mut().zip(&row) {
                *v -= f * p;
            }
            b[r] -= f * right;
        }
    }
    let mut out = [0.0; N];
    for i in 0..N {
        out[i] = b[i] / a[i][i];
    }
    Some(out)
}

/// Moves and scales points so that they lie around 0 at a distance near 1,
/// which keeps the sums below exact.
fn tidy(points: impl Iterator<Item = (f64, f64)> + Clone) -> (Map3, Map3) {
    let n = points.clone().count().max(1) as f64;
    let sum = points
        .clone()
        .fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
    let (cx, cy) = (sum.0 / n, sum.1 / n);
    let far = points.map(|p| (p.0 - cx).hypot(p.1 - cy)).sum::<f64>() / n;
    let s = 1.0 / far.max(1e-6);
    (
        [[s, 0.0, -s * cx], [0.0, s, -s * cy], [0.0, 0.0, 1.0]],
        [[1.0 / s, 0.0, cx], [0.0, 1.0 / s, cy], [0.0, 0.0, 1.0]],
    )
}

/// The best map for all of `pairs`, by least squares.
pub(super) fn fit(kind: Kind, pairs: &[Pair]) -> Option<Map3> {
    if pairs.len() < kind.needs() {
        return None;
    }
    if kind == Kind::Shift {
        let n = pairs.len() as f64;
        let sum = pairs
            .iter()
            .fold((0.0, 0.0), |s, (p, q)| (s.0 + q.0 - p.0, s.1 + q.1 - p.1));
        return Some([
            [1.0, 0.0, sum.0 / n],
            [0.0, 1.0, sum.1 / n],
            [0.0, 0.0, 1.0],
        ]);
    }
    let (from, _) = tidy(pairs.iter().map(|p| p.0));
    let (to, back) = tidy(pairs.iter().map(|p| p.1));
    let moved = pairs
        .iter()
        .map(|(p, q)| (apply(&from, *p), apply(&to, *q)));
    let made = if kind == Kind::Similar {
        let (mut a, mut b) = ([[0.0; 4]; 4], [0.0; 4]);
        for ((x, y), (u, v)) in moved {
            for (row, t) in [([x, -y, 1.0, 0.0], u), ([y, x, 0.0, 1.0], v)] {
                add(&mut a, &mut b, &row, t);
            }
        }
        let [c, s, tx, ty] = solve(a, b)?;
        [[c, -s, tx], [s, c, ty], [0.0, 0.0, 1.0]]
    } else {
        let (mut a, mut b) = ([[0.0; 8]; 8], [0.0; 8]);
        for ((x, y), (u, v)) in moved {
            let first = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y];
            let second = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y];
            add(&mut a, &mut b, &first, u);
            add(&mut a, &mut b, &second, v);
        }
        let h = solve(a, b)?;
        [[h[0], h[1], h[2]], [h[3], h[4], h[5]], [h[6], h[7], 1.0]]
    };
    Some(times(&back, &times(&made, &from)))
}

fn add<const N: usize>(a: &mut [[f64; N]; N], b: &mut [f64; N], row: &[f64; N], t: f64) {
    for i in 0..N {
        for j in 0..N {
            a[i][j] += row[i] * row[j];
        }
        b[i] += row[i] * t;
    }
}

/// How far a pair may be off and still count, in pixels.
const NEAR: f64 = 3.0;
const TRIES: usize = 3000;

pub(super) fn agree(m: &Map3, pairs: &[Pair], near: f64) -> Vec<Pair> {
    let close = |(p, q): &&Pair| {
        let r = apply(m, *p);
        (r.0 - q.0).hypot(r.1 - q.1) < near
    };
    pairs.iter().filter(close).copied().collect()
}

/// The map most pairs agree on, and how many do; `None` if too few agree for
/// it to be more than chance.
pub(super) fn find(kind: Kind, pairs: &[Pair]) -> Option<(Map3, usize)> {
    let needs = kind.needs();
    if pairs.len() < needs.max(8) {
        return None;
    }
    let mut seed = 0x2545_F491u32;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as usize % n
    };
    let mut best: Option<(Map3, usize)> = None;
    for _ in 0..TRIES {
        let some: Vec<Pair> = (0..needs).map(|_| pairs[next(pairs.len())]).collect();
        let Some(m) = fit(kind, &some) else {
            continue;
        };
        let count = agree(&m, pairs, NEAR).len();
        if best.is_none_or(|b| count > b.1) {
            best = Some((m, count));
        }
    }
    let (mut map, _) = best?;
    for _ in 0..5 {
        map = fit(kind, &agree(&map, pairs, NEAR))?;
    }
    let count = agree(&map, pairs, NEAR).len();
    // More than chance would give (Brown and Lowe's rule).
    (count as f64 > 8.0 + 0.22 * pairs.len() as f64).then_some((map, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plane_is_found_among_wrong_pairs() {
        let real = [
            [1.02, 0.05, 40.0],
            [-0.04, 0.98, -12.0],
            [0.00004, 0.00002, 1.0],
        ];
        let mut pairs: Vec<Pair> = Vec::new();
        for i in 0..120u32 {
            let p = (f64::from(i * 53 % 900), f64::from(i * 97 % 600));
            let q = if i % 3 == 0 {
                (f64::from(i * 31 % 900), f64::from(i * 71 % 600))
            } else {
                apply(&real, p)
            };
            pairs.push((p, q));
        }
        let (map, count) = find(Kind::Plane, &pairs).expect("a map");
        assert!(count >= 80, "{count}");
        for p in [(0.0, 0.0), (900.0, 0.0), (450.0, 600.0)] {
            let (a, b) = (apply(&map, p), apply(&real, p));
            assert!((a.0 - b.0).hypot(a.1 - b.1) < 0.05, "{a:?} {b:?}");
        }
        let there = times(&inverse(&map).expect("it can be undone"), &map);
        assert!((there[0][0] / there[2][2] - 1.0).abs() < 1e-9);
    }
}
