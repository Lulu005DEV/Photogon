//! Sets of linear equations of any size.

/// Gaussian elimination with the largest pivot.
pub(super) fn solved(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for i in 0..n {
        let pivot = (i..n).max_by(|&p, &q| a[p][i].abs().total_cmp(&a[q][i].abs()))?;
        if a[pivot][i].abs() < 1e-14 {
            return None;
        }
        a.swap(i, pivot);
        b.swap(i, pivot);
        let (row, right) = (a[i].clone(), b[i]);
        for r in i + 1..n {
            let f = a[r][i] / row[i];
            if f == 0.0 {
                continue;
            }
            a[r][i..]
                .iter_mut()
                .zip(&row[i..])
                .for_each(|(v, p)| *v -= f * p);
            b[r] -= f * right;
        }
    }
    for i in (0..n).rev() {
        let rest: f64 = (i + 1..n).map(|k| a[i][k] * b[k]).sum();
        b[i] = (b[i] - rest) / a[i][i];
    }
    Some(b)
}
