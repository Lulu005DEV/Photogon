//! Filter Gallery, Brush Strokes: what is sprayed or wet.

use super::kinds::FxKind;
use super::noisefn::{fractal, value};
use super::paper::{self, Rgb, Work, mix, strokes};
use super::spec::{Group, Param, Reach, Spec};
use super::util::random;
use super::{Ctx, Values};
use crate::filter::Image;

const fn new(name: &'static str, params: &'static [Param], reach: i32) -> Spec {
    Spec::new(name, Group::Strokes, params)
        .reach(Reach::Fixed(reach))
        .basic()
        .gallery()
}

static SPATTER: Spec = new(
    "Spatter",
    &[
        Param::int("Spray Radius", 0, 25, 10),
        Param::int("Smoothness", 1, 15, 5),
    ],
    30,
)
.tip("As sprayed with an airbrush that spits.");

static SPRAYED: Spec = new(
    "Sprayed Strokes",
    &[
        Param::int("Stroke Length", 0, 20, 12),
        Param::int("Spray Radius", 0, 25, 7),
        Param::choice(
            "Stroke Direction",
            &["Right Diagonal", "Horizontal", "Left Diagonal", "Vertical"],
            0,
        ),
    ],
    50,
)
.tip("Sprayed strokes in one direction.");

static SUMI: Spec = new(
    "Sumi-e",
    &[
        Param::int("Stroke Width", 3, 15, 10),
        Param::int("Stroke Pressure", 0, 15, 2),
        Param::int("Contrast", 0, 40, 16),
    ],
    40,
)
.tip("Soft blacks of a wet brush full of ink.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    Some(match kind {
        FxKind::Spatter => &SPATTER,
        FxKind::SprayedStrokes => &SPRAYED,
        FxKind::SumiE => &SUMI,
        _ => return None,
    })
}

/// Where the paint of a pixel comes from when it is sprayed.
fn spray(w: &Work, i: usize, radius: f32, size: f32) -> [f32; 2] {
    let (x, y) = w.place(i);
    let (x, y) = (x as f32 / size, y as f32 / size);
    let fine = |s: u32| value(x, y, s) + 0.5 * random(x as i32, y as i32, s + 9) - 0.75;
    [fine(95) * 2.0 * radius, fine(96) * 2.0 * radius]
}

fn spatter(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let size = 0.6 + v[1] * 0.35;
    w.done(|i| {
        let [dx, dy] = spray(w, i, v[0], size);
        w.rgb[w.near(i, dx, dy)]
    })
}

fn sprayed(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let angle = [45.0, 0.0, -45.0, 90.0][(v[2] as usize).min(3)];
    let drawn = strokes(w, &w.rgb, angle, 1.0 + v[0]);
    w.done(|i| {
        let [dx, dy] = spray(w, i, v[1], 1.6);
        drawn[w.near(i, dx, dy)]
    })
}

fn sumi(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let reach = v[0] as i32 / 2;
    // The darkest of the pixels along a short diagonal, then wetted.
    let l = w.lights();
    let picked: Vec<Rgb> = (0..w.rgb.len())
        .map(|i| {
            let along = (-reach..=reach).map(|d| w.near(i, d as f32, -d as f32));
            let j = along.min_by(|a, b| l[*a].total_cmp(&l[*b])).unwrap_or(i);
            mix(w.rgb[i], w.rgb[j], 0.45 + v[1] / 15.0 * 0.5)
        })
        .collect();
    let wet = paper::soft(&picked, w.w, w.h, v[0] * 0.12);
    let gain = 1.0 + v[2] / 40.0 * 1.6;
    w.done(|i| {
        let (x, y) = w.place(i);
        let n = (fractal(x as f32, y as f32, 9.0, 2, 97) - 0.5) * 0.08;
        wet[i].map(|p| (p - 0.42) * gain + 0.42 + n)
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    let w = || Work::new(image);
    Some(match kind {
        FxKind::Spatter => spatter(&w(), v),
        FxKind::SprayedStrokes => sprayed(&w(), v),
        FxKind::SumiE => sumi(&w(), v),
        _ => return None,
    })
}
