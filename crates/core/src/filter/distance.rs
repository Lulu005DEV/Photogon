//! Exact Euclidean distance transform (Felzenszwalb and Huttenlocher).

use rayon::prelude::*;

const FAR: f32 = 1e12;

/// For every pixel, the distance to the nearest pixel where `inside` is true.
pub fn distance_to(inside: &[bool], width: usize, height: usize) -> Vec<f32> {
    let found = search(inside, width, height);
    found.into_iter().map(|(d, _)| d.sqrt()).collect()
}

/// For every pixel, the nearest one where `inside` is true: itself if it is,
/// and any if there is none.
pub fn nearest(inside: &[bool], width: usize, height: usize) -> Vec<usize> {
    let found = search(inside, width, height);
    found.into_iter().map(|(_, at)| at).collect()
}

/// The squared distance and the place of what is nearest.
fn search(inside: &[bool], width: usize, height: usize) -> Vec<(f32, usize)> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    // Squared distances along columns first, then rows.
    let columns: Vec<Vec<(f32, usize)>> = (0..width)
        .into_par_iter()
        .map(|x| {
            let line: Vec<f32> = (0..height)
                .map(|y| if inside[y * width + x] { 0.0 } else { FAR })
                .collect();
            transform(&line)
        })
        .collect();
    let mut out = vec![(0.0, 0); width * height];
    out.par_chunks_mut(width).enumerate().for_each(|(y, row)| {
        let line: Vec<f32> = columns.iter().map(|c| c[y].0).collect();
        for (slot, (d, x)) in row.iter_mut().zip(transform(&line)) {
            *slot = (d, columns[x][y].1 * width + x);
        }
    });
    out
}

/// One-dimensional squared distance transform: the lower envelope of parabolas.
/// Each with where its parabola stands.
fn transform(f: &[f32]) -> Vec<(f32, usize)> {
    let n = f.len();
    let mut sites = vec![0usize; n];
    let mut starts = vec![0.0f32; n + 1];
    let mut k = 0usize;
    starts[0] = f32::NEG_INFINITY;
    starts[1] = f32::INFINITY;
    let cross = |q: usize, p: usize| {
        let (qf, pf) = (q as f64, p as f64);
        let top = (f64::from(f[q]) + qf * qf) - (f64::from(f[p]) + pf * pf);
        (top / (2.0 * qf - 2.0 * pf)) as f32
    };
    for q in 1..n {
        let mut s = cross(q, sites[k]);
        while s <= starts[k] && k > 0 {
            k -= 1;
            s = cross(q, sites[k]);
        }
        k += 1;
        sites[k] = q;
        starts[k] = s;
        starts[k + 1] = f32::INFINITY;
    }
    let mut k = 0usize;
    (0..n)
        .map(|q| {
            while starts[k + 1] < q as f32 {
                k += 1;
            }
            let d = q as f32 - sites[k] as f32;
            (d * d + f[sites[k]], sites[k])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{distance_to, nearest};

    #[test]
    fn distances_are_euclidean() {
        let mut inside = vec![false; 25];
        inside[12] = true;
        let d = distance_to(&inside, 5, 5);
        assert_eq!(d[12], 0.0);
        assert!((d[14] - 2.0).abs() < 1e-3);
        assert!((d[0] - 8f32.sqrt()).abs() < 1e-3);
    }

    #[test]
    fn the_nearest_is_found_too() {
        let mut inside = vec![false; 35];
        (inside[1], inside[33]) = (true, true);
        let at = nearest(&inside, 7, 5);
        assert_eq!((at[1], at[0], at[6], at[34], at[28]), (1, 1, 33, 33, 1));
    }
}
