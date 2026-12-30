//! How much each pixel stands out from the background, from colour and place
//! alone.
//!
//! Two classical measures are added up. The first asks how much the colour
//! has to change on the best way from the pixel to the background (the
//! minimum barrier distance, after Zhang and others, "Minimum Barrier Salient
//! Object Detection at 80 FPS", 2015). The second asks how unlike the colours
//! of the background the pixel is.

use super::color_model::Model;
use super::image::Image;

/// Brightness and two colour differences, each about 0 to 1.
fn channels(image: &Image) -> [Vec<f32>; 3] {
    let one = |f: fn([f32; 3]) -> f32| image.px.iter().map(|&p| f(p)).collect();
    [
        one(|p| 0.3 * p[0] + 0.59 * p[1] + 0.11 * p[2]),
        one(|p| (p[0] - p[1]) * 0.7 + 0.5),
        one(|p| (p[2] - (p[0] + p[1]) / 2.0) * 0.6 + 0.5),
    ]
}

/// The smallest spread of values on any way from a seed, for each pixel.
fn barrier(v: &[f32], w: usize, h: usize, seeds: &[bool]) -> Vec<f32> {
    let mut cost: Vec<f32> = seeds.iter().map(|&s| if s { 0.0 } else { 9.0 }).collect();
    let (mut high, mut low) = (v.to_vec(), v.to_vec());
    let mut look = |i: usize, from: usize| {
        let (top, bottom) = (high[from].max(v[i]), low[from].min(v[i]));
        if top - bottom < cost[i] {
            (cost[i], high[i], low[i]) = (top - bottom, top, bottom);
        }
    };
    for _ in 0..3 {
        for i in 0..w * h {
            if i % w > 0 {
                look(i, i - 1);
            }
            if i >= w {
                look(i, i - w);
            }
        }
        for i in (0..w * h).rev() {
            if i % w + 1 < w {
                look(i, i + 1);
            }
            if i + w < w * h {
                look(i, i + w);
            }
        }
    }
    cost
}

/// Scaled so that all but the topmost few values lie between 0 and 1.
fn scaled(mut v: Vec<f32>) -> Vec<f32> {
    let mut order = v.clone();
    order.sort_by(f32::total_cmp);
    let at = |share: f32| order[((order.len() - 1) as f32 * share) as usize];
    let (low, high) = (at(0.02), at(0.98));
    v.iter_mut()
        .for_each(|x| *x = ((*x - low) / (high - low).max(1e-6)).clamp(0.0, 1.0));
    v
}

/// How unlike the background's colours each pixel is. The background is
/// taken in parts (the sides of the picture); a pixel that is like any of
/// them is not much of an object, but one part may have the object in it, so
/// the part that finds the pixel strangest does not count.
fn unlike(image: &Image, parts: &[Vec<usize>]) -> Vec<f32> {
    let mut sum = vec![0.0f32; image.px.len()];
    let mut most = vec![0.0f32; image.px.len()];
    let mut used = 0;
    for part in parts.iter().filter(|p| !p.is_empty()) {
        let colors: Vec<[f32; 3]> = part.iter().map(|&i| image.px[i]).collect();
        let model = Model::fit(&colors, 3);
        let cost: Vec<f32> = image.px.iter().map(|&p| model.cost(p) as f32).collect();
        for (i, c) in scaled(cost).into_iter().enumerate() {
            sum[i] += c;
            most[i] = most[i].max(c);
        }
        used += 1;
    }
    if used > 2 {
        sum.iter_mut().zip(&most).for_each(|(s, m)| *s -= m);
    }
    scaled(sum)
}

/// Less change of colour than this, over all three channels, is no object.
const FAINT: f32 = 0.07;

/// A map from 0 (background) to 1 (object), or `None` if the picture is all
/// alike. `parts` are the pixels known to
/// be background, side by side; `middle` and `reach` say where in the picture
/// an object is likely, in pixels.
pub(super) fn salience(
    image: &Image,
    parts: &[Vec<usize>],
    middle: (f32, f32),
    reach: (f32, f32),
) -> Option<Vec<f32>> {
    let (w, h) = (image.w, image.h);
    let mut seeds = vec![false; w * h];
    parts.iter().flatten().for_each(|&i| seeds[i] = true);
    let mut way = vec![0.0f32; w * h];
    for channel in channels(image) {
        let cost = barrier(&channel, w, h, &seeds);
        way.iter_mut().zip(cost).for_each(|(s, c)| *s += c);
    }
    let mut order = way.clone();
    order.sort_by(f32::total_cmp);
    if order[order.len() * 49 / 50] < FAINT {
        return None;
    }
    let (way, odd) = (scaled(way), unlike(image, parts));
    let mut out: Vec<f32> = way.iter().zip(&odd).map(|(a, b)| a + b).collect();
    for (i, v) in out.iter_mut().enumerate() {
        let dx = ((i % w) as f32 - middle.0) / reach.0;
        let dy = ((i / w) as f32 - middle.1) / reach.1;
        *v *= (-0.5 * (dx * dx + dy * dy)).exp();
    }
    Some(scaled(calmed(&out, w, h)))
}

/// Averaged over the neighbours, so that texture does not break an object up.
fn calmed(v: &[f32], w: usize, h: usize) -> Vec<f32> {
    let reach = (w.max(h) / 40).max(1);
    let line = |v: &[f32], n: usize, step: usize, count: usize, next: usize| {
        let mut out = vec![0.0f32; v.len()];
        for k in 0..count {
            let at = |i: usize| v[k * next + i * step];
            for i in 0..n {
                let (a, b) = (i.saturating_sub(reach), (i + reach).min(n - 1));
                let sum: f32 = (a..=b).map(at).sum();
                out[k * next + i * step] = sum / (b - a + 1) as f32;
            }
        }
        out
    };
    let across = line(v, w, 1, h, w);
    line(&across, h, w, w, 1)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_blob_on_a_shaded_ground_stands_out() {
        let (w, h) = (60, 40);
        let px = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let inside = (20..40).contains(&x) && (10..30).contains(&y);
                if inside {
                    [0.8, 0.3, 0.2]
                } else {
                    [0.2 + x as f32 / 200.0, 0.5, 0.6]
                }
            })
            .collect();
        let image = Image::new(w, h, px);
        let top: Vec<usize> = (0..w).collect();
        let s = salience(&image, &[top], (30.0, 20.0), (30.0, 20.0)).unwrap();
        assert!(s[20 * w + 30] > 0.8, "{}", s[20 * w + 30]);
        assert!(s[5 * w + 5] < 0.2, "{}", s[5 * w + 5]);
    }
}
