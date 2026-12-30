//! Pictures and maps as the models take and give them, and changing their
//! size.

use rayon::prelude::*;

/// Red, green and blue from 0 to 1 as they stand in an sRGB file, one pixel
/// after the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<[f32; 3]>,
}

/// One number from 0 to 1 for each pixel.
#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    pub w: usize,
    pub h: usize,
    pub data: Vec<f32>,
}

/// A part of a picture: left, top, width and height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

/// The cubic curve that most programs use to change sizes.
fn cubic(x: f32) -> f32 {
    let x = x.abs();
    match x {
        x if x < 1.0 => (1.5 * x - 2.5) * x * x + 1.0,
        x if x < 2.0 => ((-0.5 * x + 2.5) * x - 4.0) * x + 2.0,
        _ => 0.0,
    }
}

/// For each new place: the first old place it takes from, and how much of
/// each. Making smaller averages over all the places that fall together.
fn shares(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let step = from as f32 / to as f32;
    let wide = step.max(1.0);
    let share = |i: usize| {
        let middle = (i as f32 + 0.5) * step;
        let first = (middle - 2.0 * wide).floor().max(0.0) as usize;
        let last = ((middle + 2.0 * wide).ceil() as usize).min(from);
        let all: Vec<f32> = (first..last)
            .map(|j| cubic((j as f32 + 0.5 - middle) / wide))
            .collect();
        let sum: f32 = all.iter().sum();
        (first, all.iter().map(|v| v / sum).collect())
    };
    (0..to).map(share).collect()
}

/// `N` numbers a pixel, first across and then down.
fn resize<const N: usize>(
    data: &[[f32; N]],
    (w, h): (usize, usize),
    (nw, nh): (usize, usize),
) -> Vec<[f32; N]> {
    let blend = |all: &[f32], at: &dyn Fn(usize) -> [f32; N]| {
        let mut sum = [0.0f32; N];
        for (k, share) in all.iter().enumerate() {
            let p = at(k);
            (0..N).for_each(|c| sum[c] += p[c] * share);
        }
        sum
    };
    let across = shares(w, nw);
    let mut wide = vec![[0.0; N]; nw * h];
    wide.par_chunks_mut(nw)
        .zip(data.par_chunks(w))
        .for_each(|(out, row)| {
            for (o, (first, all)) in out.iter_mut().zip(&across) {
                *o = blend(all, &|k| row[first + k]);
            }
        });
    let down = shares(h, nh);
    let mut out = vec![[0.0; N]; nw * nh];
    out.par_chunks_mut(nw)
        .zip(&down)
        .for_each(|(out, (first, all))| {
            for (x, o) in out.iter_mut().enumerate() {
                *o = blend(all, &|k| wide[(first + k) * nw + x]);
            }
        });
    out
}

impl Picture {
    pub fn resized(&self, w: usize, h: usize) -> Self {
        if (w, h) == (self.w, self.h) {
            return self.clone();
        }
        let rgb = resize(&self.rgb, (self.w, self.h), (w, h));
        Self { w, h, rgb }
    }

    pub fn part(&self, a: Area) -> Self {
        let rgb = rows(&self.rgb, self.w, a).copied().collect();
        Self {
            w: a.w,
            h: a.h,
            rgb,
        }
    }

    /// All of red, then green, then blue, changed by `f(value, channel)`.
    pub(crate) fn planes(&self, f: impl Fn(f32, usize) -> f32) -> Vec<f32> {
        let f = &f;
        (0..3)
            .flat_map(|c| self.rgb.iter().map(move |p| f(p[c], c)))
            .collect()
    }
}

impl Map {
    pub fn resized(&self, w: usize, h: usize) -> Self {
        if (w, h) == (self.w, self.h) {
            return self.clone();
        }
        let data: Vec<[f32; 1]> = self.data.iter().map(|v| [*v]).collect();
        let data = resize(&data, (self.w, self.h), (w, h));
        let data = data.iter().map(|v| v[0].clamp(0.0, 1.0)).collect();
        Self { w, h, data }
    }

    pub fn part(&self, a: Area) -> Self {
        let data = rows(&self.data, self.w, a).copied().collect();
        Self {
            w: a.w,
            h: a.h,
            data,
        }
    }

    /// The smallest area around all that is more than half.
    pub fn area(&self) -> Option<Area> {
        let (mut x0, mut y0, mut x1, mut y1) = (self.w, self.h, 0, 0);
        for (i, _) in self.data.iter().enumerate().filter(|(_, v)| **v > 0.5) {
            let (x, y) = (i % self.w, i / self.w);
            (x0, y0) = (x0.min(x), y0.min(y));
            (x1, y1) = (x1.max(x + 1), y1.max(y + 1));
        }
        (x1 > x0).then(|| Area {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        })
    }
}

fn rows<T>(all: &[T], w: usize, a: Area) -> impl Iterator<Item = &T> {
    all.chunks(w)
        .skip(a.y)
        .take(a.h)
        .flat_map(move |row| &row[a.x..a.x + a.w])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_even_picture_stays_even_at_any_size() {
        let p = Picture {
            w: 7,
            h: 5,
            rgb: vec![[0.25, 0.5, 0.75]; 35],
        };
        for (w, h) in [(3, 2), (7, 5), (20, 33)] {
            let q = p.resized(w, h);
            assert_eq!((q.w, q.h, q.rgb.len()), (w, h, w * h));
            let same = |p: &[f32; 3]| (p[0] - 0.25).abs() < 1e-5 && (p[2] - 0.75).abs() < 1e-5;
            assert!(q.rgb.iter().all(same));
        }
    }

    #[test]
    fn the_area_goes_round_what_is_set() {
        let mut m = Map {
            w: 6,
            h: 4,
            data: vec![0.0; 24],
        };
        assert_eq!(m.area(), None);
        m.data[8] = 1.0;
        m.data[15] = 0.8;
        let a = m.area();
        assert_eq!(
            a,
            Some(Area {
                x: 2,
                y: 1,
                w: 2,
                h: 2
            })
        );
    }
}
