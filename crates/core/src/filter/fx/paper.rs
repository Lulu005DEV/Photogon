//! What the painting, drawing and texture filters are made of: flat areas,
//! edges, strokes, and surfaces that light falls on.

use rayon::prelude::*;

use super::util::random;
use crate::filter::distance::nearest;
use crate::filter::{Image, blur};

pub type Rgb = [f32; 3];

/// The picture as straight colors, with its places on the canvas, so that
/// textures lie still while a preview moves.
pub struct Work<'a> {
    image: &'a Image,
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<Rgb>,
}

pub fn light(c: Rgb) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

pub fn times(c: Rgb, by: f32) -> Rgb {
    c.map(|v| v * by)
}

/// 0 below `low`, 1 above `high`, smooth between.
pub fn step(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A color in `levels` steps of lightness.
pub fn stepped(c: Rgb, levels: f32) -> Rgb {
    let l = light(c).max(1e-4);
    let to = (l * levels).round() / levels;
    c.map(|v| (v * to / l).min(1.0))
}

impl<'a> Work<'a> {
    pub fn new(image: &'a Image) -> Self {
        let mut rgb: Vec<Rgb> = image
            .data
            .par_iter()
            .map(|p| {
                let a = p[3].max(1e-6);
                [p[0] / a, p[1] / a, p[2] / a]
            })
            .collect();
        color_the_clear(&mut rgb, image);
        Self {
            image,
            w: image.width,
            h: image.height,
            rgb,
        }
    }

    /// The place on the canvas of pixel `i`.
    pub fn place(&self, i: usize) -> (i32, i32) {
        (
            self.image.rect.x + (i % self.w) as i32,
            self.image.rect.y + (i / self.w) as i32,
        )
    }

    pub fn lights(&self) -> Vec<f32> {
        self.rgb.par_iter().map(|c| light(*c)).collect()
    }

    /// The lightness of pixel `i` moved by `dx`, `dy`, edges repeated.
    pub fn near(&self, i: usize, dx: f32, dy: f32) -> usize {
        let x = (i % self.w) as f32 + dx;
        let y = (i / self.w) as f32 + dy;
        let x = x.round().clamp(0.0, self.w as f32 - 1.0) as usize;
        let y = y.round().clamp(0.0, self.h as f32 - 1.0) as usize;
        y * self.w + x
    }

    /// The result: a color for each pixel, under the picture's own opacity.
    pub fn done(&self, f: impl Fn(usize) -> Rgb + Sync) -> Vec<[f32; 4]> {
        self.image
            .data
            .par_iter()
            .enumerate()
            .map(|(i, p)| {
                let c = f(i).map(|v| v.clamp(0.0, 1.0) * p[3]);
                [c[0], c[1], c[2], p[3]]
            })
            .collect()
    }

    pub fn soft(&self, sigma: f32) -> Vec<Rgb> {
        soft(&self.rgb, self.w, self.h, sigma)
    }

    /// The picture in flat daubs of about `2 * radius` pixels.
    pub fn daubs(&self, radius: usize) -> Vec<Rgb> {
        daubs(&self.rgb, self.w, self.h, radius)
    }

    pub fn edges(&self, sigma: f32) -> Vec<f32> {
        let mut l = self.lights();
        blur::gaussian(&mut l, self.w, self.h, sigma);
        edges(&l, self.w, self.h)
    }
}

/// Clear pixels have no color of their own. What is moved or mixed at the edge
/// of something finds that of the nearest visible pixel there, not black.
fn color_the_clear(rgb: &mut [Rgb], image: &Image) {
    let seen: Vec<bool> = image.data.iter().map(|p| p[3] >= 0.004).collect();
    if seen.iter().all(|s| *s) || !seen.contains(&true) {
        return;
    }
    let near = nearest(&seen, image.width, image.height);
    for i in (0..rgb.len()).filter(|&i| !seen[i]) {
        rgb[i] = rgb[near[i]];
    }
}

pub fn soft(rgb: &[Rgb], w: usize, h: usize, sigma: f32) -> Vec<Rgb> {
    if sigma < 0.2 {
        return rgb.to_vec();
    }
    let planes: Vec<Vec<f32>> = (0..3)
        .map(|c| {
            let mut plane: Vec<f32> = rgb.iter().map(|p| p[c]).collect();
            blur::gaussian(&mut plane, w, h, sigma);
            plane
        })
        .collect();
    (0..rgb.len())
        .map(|i| [planes[0][i], planes[1][i], planes[2][i]])
        .collect()
}

/// Every pixel takes the average of the calmest of the four squares it is a
/// corner of (Kuwahara), which leaves flat patches with hard edges.
pub fn daubs(rgb: &[Rgb], w: usize, h: usize, radius: usize) -> Vec<Rgb> {
    if radius == 0 {
        return rgb.to_vec();
    }
    // Sums over everything above and to the left: color, lightness, squares.
    let wide = w + 1;
    let mut sums = vec![[0.0f64; 5]; wide * (h + 1)];
    for y in 0..h {
        let mut row = [0.0f64; 5];
        for x in 0..w {
            let c = rgb[y * w + x];
            let l = f64::from(light(c));
            let v = [f64::from(c[0]), f64::from(c[1]), f64::from(c[2]), l, l * l];
            (0..5).for_each(|k| row[k] += v[k]);
            let above = sums[y * wide + x + 1];
            sums[(y + 1) * wide + x + 1] = std::array::from_fn(|k| above[k] + row[k]);
        }
    }
    let r = radius as isize;
    let patch = |x0: isize, y0: isize| -> Option<(f64, Rgb)> {
        let (left, right) = (x0.max(0), (x0 + r + 1).min(w as isize));
        let (top, bottom) = (y0.max(0), (y0 + r + 1).min(h as isize));
        let n = ((right - left) * (bottom - top)) as f64;
        if right <= left || bottom <= top {
            return None;
        }
        let at = |x: isize, y: isize| sums[y as usize * wide + x as usize];
        let (a, b, c, d) = (
            at(left, top),
            at(right, top),
            at(left, bottom),
            at(right, bottom),
        );
        let s: [f64; 5] = std::array::from_fn(|k| (d[k] - b[k] - c[k] + a[k]) / n);
        // Even patches are all as calm. What is left of the sums' rounding
        // must not choose between them.
        let spread = ((s[4] - s[3] * s[3]) * 1e8).round();
        Some((spread, [s[0] as f32, s[1] as f32, s[2] as f32]))
    };
    (0..w * h)
        .into_par_iter()
        .map(|i| {
            let (x, y) = ((i % w) as isize, (i / w) as isize);
            [(x - r, y - r), (x, y - r), (x - r, y), (x, y)]
                .into_iter()
                .filter_map(|(x, y)| patch(x, y))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map_or(rgb[i], |p| p.1)
        })
        .collect()
}

/// How steep a plane is (Sobel), about 0 to 1.
pub fn edges(l: &[f32], w: usize, h: usize) -> Vec<f32> {
    (0..l.len())
        .into_par_iter()
        .map(|i| {
            let [dx, dy] = slope(l, w, h, i);
            (dx * dx + dy * dy).sqrt()
        })
        .collect()
}

/// The slope at pixel `i`, right and down.
pub fn slope(l: &[f32], w: usize, h: usize, i: usize) -> [f32; 2] {
    let (x, y) = (i % w, i / w);
    let (left, right) = (x.saturating_sub(1), (x + 1).min(w - 1));
    let (up, down) = (y.saturating_sub(1), (y + 1).min(h - 1));
    let at = |x: usize, y: usize| l[y * w + x];
    let across = |y: usize| at(right, y) - at(left, y);
    let along = |x: usize| at(x, down) - at(x, up);
    [
        (across(up) + 2.0 * across(y) + across(down)) / 4.0,
        (along(left) + 2.0 * along(x) + along(right)) / 4.0,
    ]
}

/// Averages along a line of `length` pixels at an angle in degrees, broken up
/// so that strokes begin and end in different places.
pub fn strokes(work: &Work, from: &[Rgb], degrees: f32, length: f32) -> Vec<Rgb> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let n = length.round().max(1.0) as i32;
    (0..from.len())
        .into_par_iter()
        .map(|i| {
            let (x, y) = work.place(i);
            // Neighbors along the stroke share its start, those beside do not.
            let across = (x as f32 * sin + y as f32 * cos).round() as i32;
            let start = (random(across, 7, 11) * n as f32) as i32;
            let mut sum = [0.0f32; 3];
            for k in -n / 2..=n / 2 {
                let d = (k + start % 3) as f32;
                let c = from[work.near(i, d * cos, -d * sin)];
                (0..3).for_each(|j| sum[j] += c[j]);
            }
            sum.map(|v| v / (n / 2 * 2 + 1) as f32)
        })
        .collect()
}
