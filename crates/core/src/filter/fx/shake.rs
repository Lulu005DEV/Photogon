//! Shake Reduction (basic): takes out the blur a camera makes by moving in a
//! straight line. One line is found for the whole picture.
//!
//! The length and direction come from the picture's cepstrum: a blur along a
//! line cuts even gaps into the spectrum, which show there as a dip as far
//! from the middle as the line is long. The picture is then sharpened by
//! Richardson and Lucy's method.

use rayon::prelude::*;

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::luma;
use super::{Ctx, Values};
use crate::filter::{Image, fourier};

const LONGEST: i32 = 60;

static SHAKE: Spec = Spec::new(
    "Shake Reduction",
    Group::Sharpen,
    &[
        Param::check("Find the shake automatically", true),
        Param::int("Blur Trace Length (px)", 2, LONGEST, 12),
        Param::angle("Direction", 0.0),
        Param::float("Smoothing %", 0.0, 100.0, 30.0),
        Param::float("Artifact Suppression %", 0.0, 100.0, 30.0),
    ],
)
.reach(Reach::Fixed(LONGEST * 2))
.basic()
.tip("Finds one straight-line shake for the whole picture. Curved shakes, several regions and drawing the trace are left out.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    (kind == FxKind::ShakeReduction).then_some(&SHAKE)
}

/// Side of the piece of the picture the shake is looked for in.
const SIDE: usize = 256;

/// Length in pixels and direction in degrees of a straight blur, or `None` if
/// none stands out.
pub fn find(image: &Image) -> Option<(f32, f32)> {
    if image.width < SIDE || image.height < SIDE {
        return None;
    }
    let (left, top) = ((image.width - SIDE) / 2, (image.height - SIDE) / 2);
    let window = |i: usize| {
        let t = std::f32::consts::TAU * (i as f32 + 0.5) / SIDE as f32;
        0.5 - 0.5 * t.cos()
    };
    let light: Vec<f32> = (0..SIDE * SIDE)
        .map(|i| luma(image.data[(top + i / SIDE) * image.width + left + i % SIDE]))
        .collect();
    let mean = light.iter().sum::<f32>() / light.len() as f32;
    let mut a: Vec<(f32, f32)> = light
        .iter()
        .enumerate()
        .map(|(i, v)| ((v - mean) * window(i % SIDE) * window(i / SIDE), 0.0))
        .collect();
    fourier::square(&mut a, SIDE, false);
    for v in &mut a {
        *v = ((v.0 * v.0 + v.1 * v.1 + 1e-6).ln(), 0.0);
    }
    fourier::square(&mut a, SIDE, true);
    let at = |x: i32, y: i32| {
        let wrap = |v: i32| v.rem_euclid(SIDE as i32) as usize;
        a[wrap(y) * SIDE + wrap(x)].0
    };
    // The half with y down to 0 is enough: the other mirrors it.
    let mut found = (f32::MAX, 0, 0);
    let (mut sum, mut squares, mut count) = (0.0f32, 0.0f32, 0.0f32);
    for y in 0..=LONGEST {
        for x in -LONGEST..=LONGEST {
            let far = f64::from(x).hypot(f64::from(y));
            if !(4.0..=f64::from(LONGEST)).contains(&far) || (y == 0 && x < 0) {
                continue;
            }
            // Over a small neighborhood, so that one odd value does not win.
            let mut v = 0.0;
            for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                v += at(x + dx, y + dy);
            }
            let v = v / 5.0;
            (sum, squares, count) = (sum + v, squares + v * v, count + 1.0);
            if v < found.0 {
                found = (v, x, y);
            }
        }
    }
    let mean = sum / count;
    let spread = (squares / count - mean * mean).max(0.0).sqrt();
    let (x, y) = (found.1 as f32, found.2 as f32);

    (found.0 < mean - 5.0 * spread).then(|| (x.hypot(y), (-y).atan2(x).to_degrees()))
}

/// The line as whole pixels, each with its share.
pub(super) fn trace(length: f32, angle: f32) -> Vec<(isize, isize, f32)> {
    let (sin, cos) = angle.to_radians().sin_cos();
    let steps = (length * 4.0).ceil().max(1.0) as i32;
    let mut out: Vec<(isize, isize, f32)> = Vec::new();
    for i in 0..steps {
        let t = ((i as f32 + 0.5) / steps as f32 - 0.5) * length;
        let (x, y) = (t * cos, -t * sin);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        for (dx, dy, w) in [
            (0, 0, (1.0 - fx) * (1.0 - fy)),
            (1, 0, fx * (1.0 - fy)),
            (0, 1, (1.0 - fx) * fy),
            (1, 1, fx * fy),
        ] {
            let at = (x.floor() as isize + dx, y.floor() as isize + dy);
            let share = w / steps as f32;
            match out.iter_mut().find(|p| (p.0, p.1) == at) {
                Some(p) => p.2 += share,
                None => out.push((at.0, at.1, share)),
            }
        }
    }
    out.retain(|p| p.2 > 1e-5);
    out
}

pub(super) fn along(plane: &[f32], w: usize, h: usize, line: &[(isize, isize, f32)]) -> Vec<f32> {
    let mut out = vec![0.0; plane.len()];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for &(dx, dy, share) in line {
            let from = (y as isize + dy).clamp(0, h as isize - 1) as usize * w;
            for (x, v) in row.iter_mut().enumerate() {
                let at = (x as isize + dx).clamp(0, w as isize - 1) as usize;
                *v += plane[from + at] * share;
            }
        }
    });
    out
}

/// Takes the line's blur out of the brightness; the colors follow it.
pub(super) fn unshake(image: &Image, line: &[(isize, isize, f32)], v: &Values) -> Vec<[f32; 4]> {
    const FLOOR: f32 = 1e-3;
    let (w, h) = (image.width, image.height);
    let (smooth, calm) = (v[3] / 100.0, v[4] / 100.0);
    let rounds = (24.0 - 16.0 * smooth).round() as usize;
    let blurred: Vec<f32> = image.data.iter().map(|p| luma(*p).max(FLOOR)).collect();
    let mut sharp = blurred.clone();
    for _ in 0..rounds {
        let again = along(&sharp, w, h, line);
        // Differences as small as the noise are left alone.
        let ratio: Vec<f32> = blurred
            .iter()
            .zip(&again)
            .map(|(b, a)| {
                let r = b / a.max(FLOOR);
                let damp = ((r - 1.0).abs() / (0.002 + 0.03 * smooth)).min(1.0);
                1.0 + (r - 1.0) * damp
            })
            .collect();
        // The line is the same both ways round, so it is its own mirror.
        let back = along(&ratio, w, h, line);
        for (s, r) in sharp.iter_mut().zip(back) {
            *s = (*s * r).clamp(FLOOR, 1.0);
        }
    }
    let area = |x: isize, y: isize| {
        let mut range = (f32::MAX, f32::MIN);
        for (dx, dy, _) in line {
            let l = luma(image.at(x + dx, y + dy));
            range = (range.0.min(l), range.1.max(l));
        }
        range
    };
    let one = |i: usize| {
        let p = image.data[i];
        if p[3] <= 0.0 {
            return p;
        }
        let (x, y) = ((i % w) as isize, (i / w) as isize);
        // Ringing goes beyond the values around it; hold it back.
        let (low, high) = area(x, y);
        let room = (high - low) * (1.0 - calm);
        let held = sharp[i].clamp(low - room, high + room);
        let more = held - blurred[i];
        let c = |k: usize| (p[k] + more * p[3]).clamp(0.0, p[3]);
        [c(0), c(1), c(2), p[3]]
    };
    (0..image.data.len()).into_par_iter().map(one).collect()
}

pub(super) fn run(kind: FxKind, image: &Image, _: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    if kind != FxKind::ShakeReduction {
        return None;
    }
    let shake = if v[0] >= 0.5 {
        find(image)
    } else {
        Some((v[1], v[2]))
    };
    let Some((length, angle)) = shake else {
        return Some(image.data.clone());
    };
    Some(unshake(image, &trace(length, angle), v))
}
