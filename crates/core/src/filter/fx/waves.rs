//! Ripple, Wave, Shear and Displace: distortions that move pixels by an
//! amount that depends on where they are.

use std::f32::consts::TAU;

use super::distort::warp;
use super::kinds::FxKind;
use super::noisefn::fractal;
use super::spec::{Group, Param, Reach, Spec};
use super::util::random;
use super::{Ctx, Values};
use crate::filter::Image;

static RIPPLE: Spec = Spec::new(
    "Ripple",
    Group::Distort,
    &[
        Param::float("Amount %", -999.0, 999.0, 100.0),
        Param::choice("Size", &["Small", "Medium", "Large"], 1),
    ],
)
.reach(Reach::Whole)
.spreads();

static WAVE: Spec = Spec::new(
    "Wave",
    Group::Distort,
    &[
        Param::int("Generators", 1, 5, 3),
        Param::float("Min wavelength (px)", 1.0, 999.0, 10.0),
        Param::float("Max wavelength (px)", 1.0, 999.0, 120.0),
        Param::float("Min amplitude (px)", 1.0, 999.0, 3.0),
        Param::float("Max amplitude (px)", 1.0, 999.0, 20.0),
        Param::float("Horizontal scale %", 0.0, 100.0, 100.0),
        Param::float("Vertical scale %", 0.0, 100.0, 100.0),
        Param::choice("Type", &["Sine", "Triangle", "Square"], 0),
        Param::seed("Seed"),
    ],
)
.reach(Reach::Whole)
.spreads();

static SHEAR: Spec = Spec::new(
    "Shear",
    Group::Distort,
    &[
        Param::float("Amount %", -100.0, 100.0, 40.0),
        Param::choice("Curve", &["Straight", "S bend", "Bow"], 0),
    ],
)
.reach(Reach::Whole)
.spreads()
.basic()
.tip("Slides rows sideways by a preset curve. Photoshop's editable curve is not built.");

static DISPLACE: Spec = Spec::new(
    "Displace",
    Group::Distort,
    &[
        Param::float("Horizontal scale", -100.0, 100.0, 10.0),
        Param::float("Vertical scale", -100.0, 100.0, 10.0),
        Param::choice(
            "Map",
            &["Clouds", "Waves", "Rings", "Checks", "Gradient"],
            0,
        ),
        Param::log("Map size (px)", 4.0, 500.0, 40.0),
    ],
)
.reach(Reach::Whole)
.spreads()
.basic()
.tip("Pushes pixels by a built-in map. Using a picture of your own as the map is not built.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::Ripple => Some(&RIPPLE),
        FxKind::Wave => Some(&WAVE),
        FxKind::Shear => Some(&SHEAR),
        FxKind::Displace => Some(&DISPLACE),
        _ => None,
    }
}

/// A repeating wave with period 1 in the chosen shape, from -1 to 1.
fn shape(t: f32, kind: usize) -> f32 {
    let t = t.rem_euclid(1.0);
    match kind {
        1 => 4.0 * (t - 0.5).abs() - 1.0,
        2 => {
            if t < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        _ => (t * TAU).sin(),
    }
}

fn ripple(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let size = [6.0, 14.0, 30.0][v[1] as usize];
    let amp = v[0] / 100.0 * size / 4.0;
    warp(image, ctx, |dx, dy| {
        (
            dx + amp * (TAU * dy / size).sin(),
            dy + amp * (TAU * dx / size).sin(),
        )
    })
}

fn wave(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let seed = v[8] as u32;
    let lerp = |lo: f32, hi: f32, k: f32| lo + (hi - lo) * k;
    let waves: Vec<[f32; 4]> = (0..v[0] as u32)
        .map(|g| {
            let r = |n| random(g as i32, n, seed);
            [
                lerp(v[1].min(v[2]), v[2].max(v[1]), r(0)).max(1.0),
                lerp(v[3].min(v[4]), v[4].max(v[3]), r(1)),
                r(2),
                r(3),
            ]
        })
        .collect();
    let (hs, vs, kind) = (v[5] / 100.0, v[6] / 100.0, v[7] as usize);
    warp(image, ctx, |dx, dy| {
        let (mut sx, mut sy) = (dx, dy);
        for [len, amp, p1, p2] in &waves {
            sx += hs * amp * shape(dy / len + p1, kind);
            sy += vs * amp * shape(dx / len + p2, kind);
        }
        (sx, sy)
    })
}

fn shear(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let half_h = (ctx.frame.h as f32 / 2.0).max(1.0);
    let reach = ctx.frame.w as f32 / 2.0 * v[0] / 100.0;
    warp(image, ctx, |dx, dy| {
        let t = (dy / half_h).clamp(-1.0, 1.0);
        let curve = match v[1] as usize {
            1 => (t * TAU / 4.0).sin(),
            2 => 1.0 - 2.0 * t * t,
            _ => t,
        };
        (dx - reach * curve, dy)
    })
}

fn displace(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let size = v[3];
    let map = |x: f32, y: f32| -> f32 {
        match v[2] as usize {
            0 => fractal(x, y, size, 3, 7),
            1 => 0.5 + 0.5 * (TAU * x / size).sin() * (TAU * y / (size * 1.7)).cos(),
            2 => 0.5 + 0.5 * (TAU * x.hypot(y) / size).sin(),
            3 => f32::from(((x / size).floor() + (y / size).floor()) as i32 % 2 == 0),
            _ => (x / (size * 8.0)).rem_euclid(1.0),
        }
    };
    warp(image, ctx, |dx, dy| {
        let m = map(dx, dy) * 2.0 - 1.0;
        let m2 = map(dy + 37.0, dx + 91.0) * 2.0 - 1.0;
        (dx + v[0] * m, dy + v[1] * m2)
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::Ripple => Some(ripple(image, ctx, v)),
        FxKind::Wave => Some(wave(image, ctx, v)),
        FxKind::Shear => Some(shear(image, ctx, v)),
        FxKind::Displace => Some(displace(image, ctx, v)),
        _ => None,
    }
}
