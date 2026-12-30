//! The middle value of each pixel's surroundings. The values under the window
//! are counted as it slides along a row, so a wide window costs little more
//! than a narrow one (T. S. Huang and others, "A fast two-dimensional median
//! filtering algorithm", 1979).

use rayon::prelude::*;

use super::{Image, median_wide as wide};

/// Values told apart when they are not whole steps of 255: sixteen for each.
const FINE: f32 = 4080.0;
const PLAIN: f32 = 255.0;

struct Counts {
    of: Vec<u16>,
    /// The level the middle was last found at, and how many values are below.
    at: usize,
    below: u32,
}

impl Counts {
    fn new(levels: usize) -> Self {
        Self {
            of: vec![0; levels + 1],
            at: 0,
            below: 0,
        }
    }

    fn add(&mut self, v: u16) {
        self.of[usize::from(v)] += 1;
        self.below += u32::from(usize::from(v) < self.at);
    }

    fn remove(&mut self, v: u16) {
        self.of[usize::from(v)] -= 1;
        self.below -= u32::from(usize::from(v) < self.at);
    }

    /// The level of the value that has `rank` others before it.
    fn find(&mut self, rank: u32) -> usize {
        while self.below > rank {
            self.at -= 1;
            self.below -= u32::from(self.of[self.at]);
        }
        while self.below + u32::from(self.of[self.at]) <= rank {
            self.below += u32::from(self.of[self.at]);
            self.at += 1;
        }
        self.at
    }
}

/// The same for a wide window over whole steps, a channel at a time.
fn in_columns(image: &Image, r: usize) -> Vec<[f32; 4]> {
    let level = |v: f32| (v.clamp(0.0, 1.0) * PLAIN + 0.5) as u8;
    let planes: [Vec<u8>; 4] = std::array::from_fn(|c| {
        let plane: Vec<u8> = image.data.par_iter().map(|p| level(p[c])).collect();
        wide::median(&plane, image.width, r)
    });
    let pixel = |i: usize| std::array::from_fn(|c| f32::from(planes[c][i]) / PLAIN);
    (0..image.data.len()).into_par_iter().map(pixel).collect()
}

/// Replaces each pixel with the middle value of its neighbourhood.
pub(super) fn median(image: &Image, radius: isize) -> Vec<[f32; 4]> {
    let r = radius.clamp(1, 100);
    let whole = |v: &f32| (v * PLAIN - (v * PLAIN).round()).abs() < 1e-3;
    let plain = image.data.par_iter().all(|p| p.iter().all(whole));
    if plain && r >= wide::FROM {
        return in_columns(image, r as usize);
    }
    let levels = if plain { PLAIN } else { FINE };
    let level = |v: f32| (v.clamp(0.0, 1.0) * levels + 0.5) as u16;
    let data: Vec<[u16; 4]> = image.data.par_iter().map(|p| p.map(level)).collect();
    let (w, h) = (image.width as isize, image.height as isize);
    let at = |x: isize, y: isize| (y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize;
    let rank = ((2 * r + 1) * (2 * r + 1) / 2) as u32;
    let line = |y: isize| {
        let mut counts: [Counts; 4] = std::array::from_fn(|_| Counts::new(levels as usize));
        for x in -r..=r {
            for dy in -r..=r {
                let p = data[at(x, y + dy)];
                (0..4).for_each(|c| counts[c].add(p[c]));
            }
        }
        let mut out = Vec::with_capacity(w as usize);
        for x in 0..w {
            let mut p = [0.0; 4];
            for (c, counts) in counts.iter_mut().enumerate() {
                let found = counts.find(rank);
                p[c] = if plain {
                    found as f32 / levels
                } else {
                    // The value itself, from those at this level.
                    let mut same: Vec<f32> = (-r..=r)
                        .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
                        .map(|(dx, dy)| at(x + dx, y + dy))
                        .filter(|&i| usize::from(data[i][c]) == found)
                        .map(|i| image.data[i][c])
                        .collect();
                    let nth = (rank - counts.below) as usize;
                    *same.select_nth_unstable_by(nth, f32::total_cmp).1
                };
            }
            out.push(p);
            for dy in -r..=r {
                let old = data[at(x - r, y + dy)];
                let new = data[at(x + r + 1, y + dy)];
                for c in 0..4 {
                    if old[c] != new[c] {
                        counts[c].remove(old[c]);
                        counts[c].add(new[c]);
                    }
                }
            }
        }
        out
    };
    (0..h).into_par_iter().flat_map_iter(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::IRect;

    /// Sorting every window, as a check.
    fn slowly(image: &Image, r: isize) -> Vec<[f32; 4]> {
        let one = |i: usize| {
            let (x, y) = ((i % image.width) as isize, (i / image.width) as isize);
            std::array::from_fn(|c| {
                let mut all: Vec<f32> = (-r..=r)
                    .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
                    .map(|(dx, dy)| image.at(x + dx, y + dy)[c])
                    .collect();
                all.sort_by(f32::total_cmp);
                all[all.len() / 2]
            })
        };
        (0..image.data.len()).map(one).collect()
    }

    #[test]
    fn counting_finds_what_sorting_finds() {
        let (w, h) = (31, 23);
        for fine in [false, true] {
            let value = |i: usize, c: usize| {
                let v = ((i * 7919 + c * 131) % 251) as f32 / 255.0;
                if fine { v * 0.987_654 + 0.001 } else { v }
            };
            let image = Image {
                rect: IRect::new(0, 0, w, h),
                width: w as usize,
                height: h as usize,
                open: false,
                data: (0..(w * h) as usize)
                    .map(|i| std::array::from_fn(|c| value(i, c)))
                    .collect(),
            };
            for r in [1, 4, 12, 15] {
                let (a, b) = (median(&image, r), slowly(&image, r));
                let far =
                    |(p, q): (&[f32; 4], &[f32; 4])| (0..4).any(|c| (p[c] - q[c]).abs() > 1e-5);
                assert_eq!(
                    a.iter().zip(&b).filter(|v| far(*v)).count(),
                    0,
                    "{r} {fine}"
                );
            }
        }
    }
}
