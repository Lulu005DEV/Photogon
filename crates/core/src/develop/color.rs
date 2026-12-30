//! Color, one pixel at a time: calibration, the mixer, single colors,
//! vibrance, the wheels, curves and tables.

use std::sync::Arc;

use super::curve::Curves;
use super::knobs::{HUE, Knobs, SATURATION, VIBRANCE};
use super::settings::{Develop, PointColor, Wheel};
use super::space::{
    Mat3, ONE, decode, encode, from_lch, from_oklab, hue_gap, lch, oklab, smooth, times,
};
use crate::adjust::Table3d;

/// Oklab hues of the mixer's eight colors.
const HUES: [f32; 8] = [28.0, 58.0, 105.0, 142.0, 196.0, 262.0, 302.0, 345.0];

/// The mixer color whose hue is nearest, for the picker on the picture.
pub fn mixer_of(srgb: [f32; 3]) -> usize {
    let [_, _, h] = lch(oklab(srgb.map(decode)));
    let near = |i: &usize| (hue_gap(HUES[*i], h).abs() * 100.0) as i32;
    (0..8).min_by_key(near).unwrap_or(0)
}

pub struct Colors {
    calibration: Option<(Mat3, f32)>,
    mixer: Option<[[f32; 3]; 8]>,
    points: Vec<([f32; 3], PointColor)>,
    wheels: Option<([Wheel; 4], f32, f32)>,
    curves: Curves,
    luts: Vec<(Arc<Table3d>, f32)>,
}

/// Where the primaries go: turned and paler or stronger, with white kept.
fn calibration(c: &[f32; 7]) -> Option<(Mat3, f32)> {
    if c.iter().all(|v| *v == 0.0) {
        return None;
    }
    let mut to = ONE;
    for i in 0..3 {
        let (hue, much) = (c[1 + 2 * i] / 100.0, c[2 + 2 * i] / 100.0);
        // Red turns to yellow and to magenta, green to cyan and to yellow.
        let (up, down) = ((i + 1) % 3, (i + 2) % 3);
        let mut own = [0.0; 3];
        own[i] = 1.0 + 0.35 * much;
        own[up] = 0.35 * hue.max(0.0) - 0.175 * much;
        own[down] = 0.35 * (-hue).max(0.0) - 0.175 * much;
        (0..3).for_each(|k| to[k][i] = own[k]);
    }
    for row in &mut to {
        let sum: f32 = row.iter().sum();
        row.iter_mut().for_each(|v| *v /= sum.max(1e-3));
    }
    Some((to, c[0] / 100.0))
}

impl Colors {
    pub fn new(d: &Develop) -> Self {
        let g = &d.grading;
        let graded = g
            .wheels
            .iter()
            .any(|w| w.saturation != 0.0 || w.luminance != 0.0);
        let mixed = d.mixer.iter().flatten().any(|v| *v != 0.0);
        let shifted = |p: &&PointColor| p.shift != [0.0; 3];
        let tables = g.luts.iter().filter(|l| l.amount > 0.0);
        Self {
            calibration: calibration(&d.calibration),
            mixer: mixed.then_some(d.mixer),
            points: d
                .points
                .iter()
                .filter(shifted)
                .map(|p| (lch(oklab(p.color.map(decode))), *p))
                .collect(),
            wheels: graded.then_some((g.wheels, g.blending / 100.0, g.balance / 100.0)),
            curves: Curves::new(&d.curve),
            luts: tables
                .filter_map(|l| Some((l.table.table()?, l.amount / 100.0)))
                .collect(),
        }
    }

    /// Whether the picture is to be seen by hue at all.
    fn by_hue(&self, k: &Knobs) -> bool {
        self.mixer.is_some()
            || self.wheels.is_some()
            || !self.points.is_empty()
            || [HUE, SATURATION, VIBRANCE].iter().any(|&i| k.0[i] != 0.0)
    }

    /// From linear sRGB, which may lie outside 0 to 1, to sRGB as it is shown.
    pub fn apply(&self, mut c: [f32; 3], k: &Knobs) -> [f32; 3] {
        if let Some((m, tint)) = &self.calibration {
            c = times(m, c);
            if *tint != 0.0 {
                let dark = 1.0 - smooth(0.0, 0.45, encode(c[1].max(0.0)));
                c[1] *= 1.0 - 0.25 * tint * dark;
            }
        }
        if self.by_hue(k) {
            c = from_oklab(self.hues(lch(oklab(c)), k));
        }
        c = inside(c).map(encode);
        c = self.curves.apply(c);
        for (table, much) in &self.luts {
            let to = table.sample(c);
            c = std::array::from_fn(|i| c[i] + (to[i] - c[i]) * much);
        }
        c
    }

    fn hues(&self, own: [f32; 3], k: &Knobs) -> [f32; 3] {
        let [mut l, mut c, mut h] = own;
        let colored = smooth(0.01, 0.05, own[1]);
        if let Some(m) = &self.mixer {
            let i = HUES.iter().rposition(|v| *v <= own[2]).unwrap_or(7);
            let (from, to) = (HUES[i], HUES[(i + 1) % 8]);
            let span = hue_gap(from, to).rem_euclid(360.0);
            let t = smooth(0.0, 1.0, (own[2] - from).rem_euclid(360.0) / span);
            let part = |k: usize| (m[i][k] + (m[(i + 1) % 8][k] - m[i][k]) * t) / 100.0;
            h += part(0) * 32.0;
            c *= stronger(part(1));
            l *= 1.0 + part(2) * 0.42 * colored * (own[1] / 0.12).min(1.0);
        }
        for (of, p) in &self.points {
            let reach = 0.35 + p.range / 100.0 * 1.3;
            let hue = hue_gap(of[2], own[2]).abs() / (24.0 * reach);
            let much = (own[1] - of[1]).abs() / (0.09 * reach);
            let light = (own[0] - of[0]).abs() / (0.38 * reach);
            let away = (hue * hue + much * much + light * light).sqrt();
            let w = 1.0 - smooth(0.45, 1.0, away);
            h += p.shift[0] / 100.0 * 60.0 * w;
            c *= 1.0 + (stronger(p.shift[1] / 100.0) - 1.0) * w;
            l *= 1.0 + p.shift[2] / 100.0 * 0.5 * w;
        }
        h += k.0[HUE] / 100.0 * 180.0;
        let vibrance = k.0[VIBRANCE] / 100.0;
        if vibrance != 0.0 {
            // Pale colors more than strong ones, and skin less than others.
            let pale = 1.0 - smooth(0.02, 0.24, c);
            let skin = 1.0 - 0.6 * (1.0 - smooth(12.0, 40.0, hue_gap(58.0, h).abs()));
            c *= 1.0
                + vibrance
                    * if vibrance > 0.0 {
                        1.1 * pale * skin
                    } else {
                        0.4 + 0.6 * pale
                    };
        }
        c *= stronger(k.0[SATURATION] / 100.0);
        let mut lab = from_lch([l, c.max(0.0), h]);
        if let Some((wheels, blending, balance)) = &self.wheels {
            grade(&mut lab, wheels, *blending, *balance);
        }
        lab
    }
}

/// -1 is gray and 1 is twice as strong.
fn stronger(v: f32) -> f32 {
    (1.0 + v).max(0.0)
}

fn grade(lab: &mut [f32; 3], wheels: &[Wheel; 4], blending: f32, balance: f32) {
    let l = lab[0].clamp(0.0, 1.0);
    let middle = 0.55 - balance * 0.25;
    let soft = 0.12 + blending * 0.5;
    let high = smooth(middle - soft * 0.3, middle + soft, l);
    let low = 1.0 - smooth(middle - soft, middle + soft * 0.3, l);
    let mid = (1.0 - high - low).max(0.0) + 0.5 * high.min(low);
    // Black and white have no room for a color.
    let room = smooth(0.0, 0.18, l) * (1.0 - smooth(0.9, 1.06, l));
    for (w, part) in wheels.iter().zip([low, mid, high, 1.0]) {
        let [_, a, b] = from_lch([
            0.0,
            w.saturation / 100.0 * 0.13 * part * (0.25 + 0.75 * room),
            w.hue,
        ]);
        lab[1] += a;
        lab[2] += b;
        lab[0] *= 1.0 + w.luminance / 100.0 * 0.22 * part;
    }
}

/// Makes a color that the screen cannot show just pale enough to be shown.
fn inside(c: [f32; 3]) -> [f32; 3] {
    let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let y = y.clamp(0.0, 1.0);
    let mut keep = 1.0f32;
    for v in c {
        if v > 1.0 {
            keep = keep.min((1.0 - y) / (v - y).max(1e-6));
        } else if v < 0.0 {
            keep = keep.min(y / (y - v).max(1e-6));
        }
    }
    if keep >= 1.0 {
        return c;
    }
    // Half of it by paling, the rest is cut: pure light stays strong.
    let keep = keep.max(0.0).sqrt();
    c.map(|v| (y + (v - y) * keep).clamp(0.0, 1.0))
}
