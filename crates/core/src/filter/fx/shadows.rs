//! Shadows/Highlights. How bright the surroundings of a pixel are says whether
//! it is treated; only its brightness changes, and its color goes with it.

use rayon::prelude::*;

use super::Values;
use super::shadows_math::{color_gain, lifted, middle, strength, treated};
use super::tone::{lum3, pack};
use crate::filter::bare::colors;
use crate::filter::{Image, blur};

/// The blur of a pixel's own brightness that others are compared with, and
/// that of the surroundings for each pixel of the radius.
const OWN: f32 = 1.3559;
const AROUND: f32 = 1.1424;
/// The surroundings are worked out for this many brightnesses of the pixel in
/// the middle, and mixed for those between.
const LEVELS: usize = 17;

/// Cells of a grid laid over the picture.
struct Grid {
    step: usize,
    wide: usize,
    high: usize,
}

impl Grid {
    /// The value at a pixel between the middles of four cells.
    fn read(&self, cells: &[f32], x: usize, y: usize) -> f32 {
        let place = |v: usize, count: usize| {
            let at = (v as f32 + 0.5) / self.step as f32 - 0.5;
            let at = at.clamp(0.0, count as f32 - 1.0);
            (at as usize, (at as usize + 1).min(count - 1), at.fract())
        };
        let ((x0, x1, fx), (y0, y1, fy)) = (place(x, self.wide), place(y, self.high));
        let row = |y: usize| {
            let (a, b) = (cells[y * self.wide + x0], cells[y * self.wide + x1]);
            a + (b - a) * fx
        };
        row(y0) + (row(y1) - row(y0)) * fy
    }

    /// Light averaged over the surroundings, where pixels count less the
    /// farther their brightness is from `middle`.
    fn around(&self, light: &[f32], width: usize, sigma: f32, middle: f32) -> Vec<f32> {
        let mut sums = vec![0.0; self.wide * self.high];
        let mut weights = sums.clone();
        for (i, &l) in light.iter().enumerate() {
            let cell = i / width / self.step * self.wide + i % width / self.step;
            let weight = (1.0 - (l - middle).abs()).max(0.0);
            sums[cell] += weight * l;
            weights[cell] += weight;
        }
        for plane in [&mut sums, &mut weights] {
            blur::four_means(plane, self.wide, self.high, sigma / self.step as f32);
        }
        let mean = |(s, w): (f32, f32)| if w > 1e-6 { s / w } else { middle };
        sums.into_iter().zip(weights).map(mean).collect()
    }
}

/// How bright the surroundings of each pixel are. Across a strong edge they
/// count for little, which keeps halos small.
fn surroundings(light: &[f32], width: usize, height: usize, radius: f32) -> Vec<f32> {
    let mut own = light.to_vec();
    blur::four_means(&mut own, width, height, OWN);
    let sigma = AROUND * radius;
    if sigma < 0.3 {
        return own;
    }
    let step = ((sigma / 4.0) as usize).max(1);
    let grid = Grid {
        step,
        wide: width.div_ceil(step),
        high: height.div_ceil(step),
    };
    let last = (LEVELS - 1) as f32;
    let levels: Vec<Vec<f32>> = (0..LEVELS)
        .into_par_iter()
        .map(|k| grid.around(light, width, sigma, k as f32 / last))
        .collect();
    let one = |(i, own): (usize, &f32)| {
        let at = own.clamp(0.0, 1.0) * last;
        let k = (at as usize).min(LEVELS - 2);
        let read = |k: usize| grid.read(&levels[k], i % width, i / width);
        read(k) + (read(k + 1) - read(k)) * (at - k as f32)
    };
    own.par_iter().enumerate().map(one).collect()
}

/// Stretches the brightness so that these shares (in percent) of the pixels
/// become black and white.
fn clipped(bright: &mut [f32], seen: impl Fn(usize) -> bool, black: f32, white: f32) {
    const STEPS: usize = 4096;
    let mut counts = vec![0u32; STEPS];
    let top = (STEPS - 1) as f32;
    for (_, y) in bright.iter().enumerate().filter(|(i, _)| seen(*i)) {
        counts[(y.clamp(0.0, 1.0) * top).round() as usize] += 1;
    }
    let all: u32 = counts.iter().sum();
    let find = |share: f32, order: &mut dyn Iterator<Item = usize>| {
        let room = (share / 100.0 * all as f32) as u32;
        let mut sum = 0;
        for k in order {
            sum += counts[k];
            if sum > room {
                return Some(k as f32 / top);
            }
        }
        None
    };
    let low = find(black, &mut (0..STEPS)).filter(|_| black > 0.0);
    let high = find(white, &mut (0..STEPS).rev()).filter(|_| white > 0.0);
    let (low, high) = (low.unwrap_or(0.0), high.unwrap_or(1.0));
    if all > 0 && high - low > 1e-3 {
        let stretched = |y: &mut f32| *y = ((*y - low) / (high - low)).clamp(0.0, 1.0);
        bright.iter_mut().for_each(stretched);
    }
}

pub(super) fn run(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    // Settings from before highlights had their own have a zero there.
    let or = |own: f32, first: f32| if own > 0.0 { own } else { first };
    let (up, down) = (v[0], v[1]);
    let any = up > 0.0 || down > 0.0;
    if !any && v[7] == 0.0 {
        return image.data.clone();
    }
    let own = colors(image);
    let colors: Vec<[f32; 3]> = own.data.iter().map(|p| [p[0], p[1], p[2]]).collect();
    let most = |c: &[f32; 3]| c[0].max(c[1]).max(c[2]);
    let light: Vec<f32> = colors.iter().map(|c| (most(c) + lum3(*c)) / 2.0).collect();
    let near = |radius: f32| surroundings(&light, image.width, image.height, radius);
    let radii = [v[3], or(v[5], v[3])];
    let by_dark = (up > 0.0).then(|| near(radii[0]));
    let by_light = match &by_dark {
        _ if down <= 0.0 => None,
        Some(same) if radii[0] == radii[1] => Some(same.clone()),
        _ => Some(near(radii[1])),
    };
    let (dark, bright) = (treated(v[2]), treated(or(v[4], v[2])));
    let (lift, press) = (strength(up), strength(down));
    let middle = middle(v[7]);
    let level = |near: f32| (near.clamp(0.0, 1.0) * 255.0).round() as usize;
    let new = |(i, c): (usize, &[f32; 3])| {
        let mut out = *c;
        if let Some(near) = &by_dark {
            let much = dark[level(near[i])];
            out = out.map(|v| v + much * (lifted(lift, v) - v));
        }
        if let Some(near) = &by_light {
            let much = bright[255 - level(near[i])];
            for (o, v) in out.iter_mut().zip(c) {
                *o -= much * (lifted(press, 1.0 - v) - (1.0 - v));
            }
        }
        middle(lum3(out).clamp(0.0, 1.0))
    };
    let mut after: Vec<f32> = colors.par_iter().enumerate().map(new).collect();
    if any {
        clipped(&mut after, |i| image.data[i][3] > 0.0, v[8], v[9]);
    }
    let gain = color_gain(if any { v[6] } else { 0.0 });
    let joined = |((c, p), &y): ((&[f32; 3], &[f32; 4]), &f32)| {
        let was = lum3(*c);
        let change = (y - was).abs() / y.max(was).max(1e-6);
        let away = c.map(|v| (v - was) * gain(change));
        // A color that would leave the range is brought nearer to gray.
        let room = |d: f32| match d {
            d if d > 1e-9 => (1.0 - y) / d,
            d if d < -1e-9 => y / -d,
            _ => 1.0,
        };
        let part = away.iter().fold(1.0, |a: f32, d| a.min(room(*d))).max(0.0);
        pack(away.map(|d| y + d * part), p[3])
    };
    let pairs = colors.par_iter().zip(&image.data).zip(&after);
    pairs.map(joined).collect()
}
