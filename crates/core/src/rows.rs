//! Doing the same to many pixels: on all processors when there are enough of
//! them to be worth it.

use rayon::prelude::*;

/// Below this many pixels one thread is as quick as handing them out.
const FEW: usize = 12_000;

/// Hands `f` every row of `w`, with its number.
pub(crate) fn rows<T: Send>(data: &mut [T], w: usize, f: impl Fn(usize, &mut [T]) + Sync + Send) {
    let w = w.max(1);
    if data.len() < FEW {
        data.chunks_mut(w).enumerate().for_each(|(y, r)| f(y, r));
        return;
    }
    let least = (FEW / 4).div_ceil(w);
    data.par_chunks_mut(w)
        .with_min_len(least)
        .enumerate()
        .for_each(|(y, r)| f(y, r));
}

/// `f` of each.
pub(crate) fn map<A: Sync, B: Send>(from: &[A], f: impl Fn(&A) -> B + Sync + Send) -> Vec<B> {
    if from.len() < FEW {
        return from.iter().map(f).collect();
    }
    from.par_iter().with_min_len(FEW / 4).map(f).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn many_and_few_come_out_the_same() {
        for n in [10_usize, 50_000] {
            let from: Vec<u32> = (0..n as u32).collect();
            let twice = super::map(&from, |v| v * 2);
            assert!(twice.iter().enumerate().all(|(i, v)| *v == i as u32 * 2));
            let mut out = vec![0; n];
            super::rows(&mut out, 7, |y, row| {
                row.iter_mut().enumerate().for_each(|(x, v)| *v = y * 7 + x);
            });
            assert!(out.iter().enumerate().all(|(i, v)| *v == i));
        }
    }
}
