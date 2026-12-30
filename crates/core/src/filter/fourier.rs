//! A plain fast Fourier transform for square pictures whose side is a power
//! of two. Used to find how a picture was blurred.

/// Real and imaginary part.
type C = (f32, f32);

fn line(a: &mut [C], inverse: bool) {
    let n = a.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let turn = std::f32::consts::TAU / len as f32 * if inverse { 1.0 } else { -1.0 };
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (sin, cos) = (turn * k as f32).sin_cos();
                let (u, v) = (a[start + k], a[start + k + len / 2]);
                let w = (v.0 * cos - v.1 * sin, v.0 * sin + v.1 * cos);
                a[start + k] = (u.0 + w.0, u.1 + w.1);
                a[start + k + len / 2] = (u.0 - w.0, u.1 - w.1);
            }
        }
        len <<= 1;
    }
}

/// Transforms an `n` by `n` picture in place; the inverse is not scaled.
pub fn square(a: &mut [C], n: usize, inverse: bool) {
    for row in a.chunks_exact_mut(n) {
        line(row, inverse);
    }
    let mut column = vec![(0.0, 0.0); n];
    for x in 0..n {
        for y in 0..n {
            column[y] = a[y * n + x];
        }
        line(&mut column, inverse);
        for y in 0..n {
            a[y * n + x] = column[y];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back_gives_the_same_picture() {
        let n = 32;
        let from: Vec<C> = (0..n * n)
            .map(|i| (((i * 37) % 101) as f32 / 101.0, 0.0))
            .collect();
        let mut a = from.clone();
        square(&mut a, n, false);
        square(&mut a, n, true);
        let scale = (n * n) as f32;
        assert!(
            a.iter()
                .zip(&from)
                .all(|(p, q)| (p.0 / scale - q.0).abs() < 1e-4 && (p.1 / scale).abs() < 1e-4)
        );
    }
}
