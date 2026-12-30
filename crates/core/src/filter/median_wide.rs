//! The middle value under a wide window. Every column of the window keeps its
//! own counts, and the window's are the sum of those, so its width costs
//! nothing (S. Perreault and P. Hébert, "Median filtering in constant time",
//! 2007). For pictures whose values are whole steps of 255.

use rayon::prelude::*;

const LEVELS: usize = 256;
type Counts = [u16; LEVELS];

/// From this radius on it is quicker than sliding along the row.
pub(super) const FROM: isize = 12;

fn add(to: &mut Counts, from: &Counts) {
    to.iter_mut().zip(from).for_each(|(t, f)| *t += f);
}

fn swap(to: &mut Counts, gone: &Counts, new: &Counts) {
    for ((t, g), n) in to.iter_mut().zip(gone).zip(new) {
        *t = t.wrapping_add(*n).wrapping_sub(*g);
    }
}

/// The value with `rank` others before it.
fn find(counts: &Counts, rank: u32) -> u8 {
    let mut before = 0u32;
    for (block, part) in counts.chunks_exact(16).enumerate() {
        let here: u32 = part.iter().map(|c| u32::from(*c)).sum();
        if before + here > rank {
            for (i, c) in part.iter().enumerate() {
                before += u32::from(*c);
                if before > rank {
                    return (block * 16 + i) as u8;
                }
            }
        }
        before += here;
    }
    255
}

/// One channel; `w` values a row.
pub(super) fn median(plane: &[u8], w: usize, r: usize) -> Vec<u8> {
    let h = plane.len() / w.max(1);
    if plane.windows(2).all(|p| p[0] == p[1]) {
        return plane.to_vec();
    }
    let rank = ((2 * r + 1) * (2 * r + 1) / 2) as u32;
    let row = |y: isize| {
        let y = y.clamp(0, h as isize - 1) as usize;
        &plane[y * w..(y + 1) * w]
    };
    // Each band of rows begins by counting a whole window.
    let band = (h / rayon::current_num_threads().max(1)).max(2 * r + 1);
    let mut out = vec![0; plane.len()];
    out.par_chunks_mut(band * w)
        .enumerate()
        .for_each(|(n, out)| {
            let top = (n * band) as isize;
            let r = r as isize;
            let mut columns: Vec<Counts> = vec![[0; LEVELS]; w];
            for y in top - r..=top + r {
                for (column, v) in columns.iter_mut().zip(row(y)) {
                    column[usize::from(*v)] += 1;
                }
            }
            for (dy, line) in out.chunks_mut(w).enumerate() {
                let y = top + dy as isize;
                let place = |x: isize| x.clamp(0, w as isize - 1) as usize;
                let mut window = [0; LEVELS];
                for x in -r..=r {
                    add(&mut window, &columns[place(x)]);
                }
                for (x, o) in line.iter_mut().enumerate() {
                    *o = find(&window, rank);
                    let x = x as isize;
                    let (gone, new) = (place(x - r), place(x + r + 1));
                    if gone != new {
                        swap(&mut window, &columns[gone], &columns[new]);
                    }
                }
                for ((column, gone), new) in columns.iter_mut().zip(row(y - r)).zip(row(y + r + 1))
                {
                    column[usize::from(*gone)] -= 1;
                    column[usize::from(*new)] += 1;
                }
            }
        });
    out
}
