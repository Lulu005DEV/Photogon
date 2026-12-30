//! How a camera turned light into numbers, worked out from the pictures.

use super::solving::solved;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::transfer::srgb_to_linear;

/// How far a number is from the ends, where it says little.
pub(super) fn trust(v: f32) -> f32 {
    let x = (v - 0.5).abs() * 2.0;
    (1.0 - x.powi(4)).max(0.0) * (1.0 - ((v - 0.97) / 0.025).clamp(0.0, 1.0)).max(0.002)
        + if (0.004..0.985).contains(&v) {
            1e-3
        } else {
            0.0
        }
}

/// The logarithm of light for each number from 0 to 255, for each channel.
pub(super) type Curves = [Vec<f32>; 3];

pub(super) fn straight() -> Curves {
    let one: Vec<f32> = (0..256)
        .map(|i| srgb_to_linear((i as f32).max(0.5) / 255.0).ln())
        .collect();
    std::array::from_fn(|_| one.clone())
}

pub(super) fn read(curve: &[f32], v: f32) -> f32 {
    let x = v.clamp(0.0, 1.0) * 255.0;
    let i = (x as usize).min(254);
    curve[i] + (curve[i + 1] - curve[i]) * (x - i as f32)
}

/// Places spread over the picture that all shots show.
pub(super) fn places(rect: IRect) -> Vec<(i32, i32)> {
    let n = 14;
    let at = |i: i32, from: i32, size: i32| from + (2 * i + 1) * size / (2 * n);
    (0..n * n)
        .map(|k| (at(k % n, rect.x, rect.w), at(k / n, rect.y, rect.h)))
        .collect()
}

/// A calm color near a place: the mean of a few pixels.
pub(super) fn calm(doc: &Document, id: LayerId, (x, y): (i32, i32)) -> Option<[f32; 3]> {
    let px = doc.layer(id)?.read_canvas(IRect::new(x - 1, y - 1, 3, 3));
    if px.iter().any(|p| p[3] < 0.999) {
        return None;
    }
    Some([0, 1, 2].map(|k| px.iter().map(|p| p[k]).sum::<f32>() / 9.0))
}

/// How much more light each picture had than the first, from the pictures: by
/// how the middle tones differ.
pub(super) fn guessed(doc: &Document, ids: &[LayerId], rect: IRect) -> Vec<f64> {
    let at = places(rect);
    let seen: Vec<Vec<Option<[f32; 3]>>> = ids
        .iter()
        .map(|id| at.iter().map(|p| calm(doc, *id, *p)).collect())
        .collect();
    let mut out = vec![0.0f64];
    for i in 1..ids.len() {
        let mut steps: Vec<f32> = Vec::new();
        for (a, b) in seen[i - 1].iter().zip(&seen[i]) {
            if let (Some(a), Some(b)) = (a, b) {
                let (u, v) = (a[1], b[1]);
                if (0.05..0.93).contains(&u) && (0.05..0.93).contains(&v) {
                    steps.push((srgb_to_linear(v) / srgb_to_linear(u)).ln());
                }
            }
        }
        steps.sort_by(f32::total_cmp);
        let step = steps.get(steps.len() / 2).copied().unwrap_or(0.0);
        out.push(out[i - 1] + f64::from(step));
    }
    out
}

/// The camera's curves, if the pictures say enough about them.
pub(super) fn curves(
    doc: &Document,
    ids: &[LayerId],
    light: &[f64],
    rect: IRect,
) -> Option<Curves> {
    let at = places(rect);
    let seen: Vec<Vec<Option<[f32; 3]>>> = ids
        .iter()
        .map(|id| at.iter().map(|p| calm(doc, *id, *p)).collect())
        .collect();
    let number = |c: [f32; 3], k: usize| (c[k] * 255.0).round().clamp(0.0, 255.0);
    // One round for a channel: the curve and the light of each place.
    let round = |k: usize, used: &[bool]| -> Option<Vec<f64>> {
        let n = 256 + at.len();
        let (mut a, mut b) = (vec![vec![0.0f64; n]; n], vec![0.0f64; n]);
        let mut add = |row: &[(usize, f64)], want: f64| {
            for (i, x) in row {
                b[*i] += x * want;
                for (j, y) in row {
                    a[*i][*j] += x * y;
                }
            }
        };
        let mut count = 0;
        for p in (0..at.len()).filter(|p| used[*p]) {
            for (s, l) in seen.iter().zip(light) {
                let Some(c) = s[p] else {
                    continue;
                };
                let z = number(c, k);
                let w = f64::from(trust(z / 255.0));
                count += usize::from(w > 0.05);
                add(&[(z as usize, w), (256 + p, -w)], w * l);
            }
        }
        if count < at.len() / 2 {
            return None;
        }
        add(&[(118, 100.0)], 0.0);
        for z in 1..255 {
            let w = 9.0 * f64::from(trust(z as f32 / 255.0)).max(0.15);
            add(&[(z - 1, w), (z, -2.0 * w), (z + 1, w)], 0.0);
        }
        for (i, row) in a.iter_mut().enumerate() {
            row[i] += 1e-9;
        }
        solved(a, b)
    };
    let one = |k: usize| -> Option<Vec<f32>> {
        let mut used = vec![true; at.len()];
        let mut found = round(k, &used)?;
        // Where something moved the pictures do not agree; those places are
        // left out, the worst first.
        for limit in [0.9, 0.45, 0.25] {
            for (p, used) in used.iter_mut().enumerate() {
                let off = |(s, l): (&Vec<Option<[f32; 3]>>, &f64)| {
                    let z = number(s[p]?, k);
                    let sure = trust(z / 255.0) > 0.15;
                    sure.then(|| (found[z as usize] - found[256 + p] - l).abs())
                };
                let all = seen.iter().zip(light).filter_map(off);
                *used &= all.fold(0.0, f64::max) < limit;
            }
            found = round(k, &used)?;
        }
        // Light only ever grows with the number.
        let mut out: Vec<f32> = found[..256].iter().map(|v| *v as f32).collect();
        for z in 1..256 {
            out[z] = out[z].max(out[z - 1] + 1e-4);
        }
        (out[255] - out[0] > 1.0 && out.iter().all(|v| v.is_finite())).then_some(out)
    };
    Some([one(0)?, one(1)?, one(2)?])
}
