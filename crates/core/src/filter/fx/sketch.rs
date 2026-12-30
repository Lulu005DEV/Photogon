//! Filter Gallery, Sketch: drawings in the foreground and background colors,
//! tones and reliefs.

use super::kinds::FxKind;
use super::noisefn::value;
use super::paper::{Rgb, Work, mix, slope, step};
use super::spec::{Group, Param, Reach, Spec};
use super::surface::{LIGHTS, toward};
use super::util::random;
use super::{Ctx, Values};
use crate::filter::{Image, blur};

pub(super) const fn new(name: &'static str, params: &'static [Param], reach: i32) -> Spec {
    Spec::new(name, Group::Sketch, params)
        .reach(Reach::Fixed(reach))
        .basic()
        .gallery()
}

/// Every one of them starts with its two colors.
pub(super) const INK: [Param; 6] = [
    Param::red("Foreground", 0.0),
    Param::green(0.0),
    Param::blue(0.0),
    Param::red("Background", 1.0),
    Param::green(1.0),
    Param::blue(1.0),
];

pub(super) const DIRECTIONS: &[&str] =
    &["Right Diagonal", "Horizontal", "Left Diagonal", "Vertical"];

/// The foreground color at 0 and the background color at 1.
pub(super) fn between(v: &Values, t: f32) -> Rgb {
    mix([v[0], v[1], v[2]], [v[3], v[4], v[5]], t)
}

macro_rules! drawing {
    ($name:literal, $reach:literal, [$($param:expr),+ $(,)?], $tip:literal) => {
        new(
            $name,
            &[INK[0], INK[1], INK[2], INK[3], INK[4], INK[5], $($param),+],
            $reach,
        )
        .palette()
        .tip($tip)
    };
}
pub(super) use drawing;

static BAS_RELIEF: Spec = drawing!(
    "Bas Relief",
    20,
    [
        Param::int("Detail", 1, 15, 13),
        Param::int("Smoothness", 1, 15, 3),
        Param::choice("Light", LIGHTS, 0),
    ],
    "Carved in low relief and lit from one side."
);

static CHALK_CHARCOAL: Spec = drawing!(
    "Chalk & Charcoal",
    30,
    [
        Param::int("Charcoal Area", 0, 20, 6),
        Param::int("Chalk Area", 0, 20, 6),
        Param::int("Stroke Pressure", 0, 5, 1),
    ],
    "Charcoal for the shadows, chalk for the light, on gray paper."
);

static CHARCOAL: Spec = drawing!(
    "Charcoal",
    30,
    [
        Param::int("Charcoal Thickness", 1, 7, 1),
        Param::int("Detail", 0, 5, 5),
        Param::int("Light/Dark Balance", 0, 100, 50),
    ],
    "Smudged strokes for the tones, bold lines for the edges."
);

static CHROME: Spec = new(
    "Chrome",
    &[
        Param::int("Detail", 0, 10, 4),
        Param::int("Smoothness", 0, 10, 7),
    ],
    40,
)
.tip("A polished metal surface: light parts are high, dark ones low.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    Some(match kind {
        FxKind::BasRelief => &BAS_RELIEF,
        FxKind::ChalkCharcoal => &CHALK_CHARCOAL,
        FxKind::Charcoal => &CHARCOAL,
        FxKind::Chrome => &CHROME,
        _ => return None,
    })
}

/// Lightness, softened.
pub(super) fn tones(w: &Work, sigma: f32) -> Vec<f32> {
    let mut l = w.lights();
    blur::gaussian(&mut l, w.w, w.h, sigma);
    l
}

/// Noise drawn out into strokes in one of `DIRECTIONS`.
pub(super) fn hatch((x, y): (i32, i32), direction: usize, length: f32, seed: u32) -> f32 {
    let (x, y) = (x as f32, y as f32);
    let (across, along) = match direction {
        0 => ((x + y) * 0.71, (x - y) * 0.71),
        1 => (y, x),
        2 => ((x - y) * 0.71, (x + y) * 0.71),
        _ => (x, y),
    };
    let row = across.round();
    let shift = random(row as i32, 3, seed) * 97.0;
    0.7 * value(along / length.max(1.0) + shift, row, seed) + 0.3 * random(x as i32, y as i32, seed)
}

fn bas_relief(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let l = tones(w, 0.4 + v[7] * 0.35 + (15.0 - v[6]) * 0.12);
    let [lx, ly] = toward(v[8]);
    w.done(|i| {
        let [dx, dy] = slope(&l, w.w, w.h, i);
        let lit = -(dx * lx + dy * ly) * (2.0 + v[6] * 0.7);
        between(v, 0.3 + 0.35 * l[i] + lit)
    })
}

fn chalk_charcoal(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let l = tones(w, 1.2);
    let soft = 0.4 / (1.0 + v[8] * 0.8);
    w.done(|i| {
        let at = w.place(i);
        let coal = hatch(at, 0, 9.0, 201) - 0.5;
        let chalk = hatch(at, 2, 9.0, 202) - 0.5;
        let dark = step(-soft, soft, v[6] * 0.05 - l[i] + coal * 0.5);
        let light = step(-soft, soft, l[i] - (1.0 - v[7] * 0.05) + chalk * 0.5);
        let gray = [0.62; 3];
        let c = mix(gray, between(v, 1.0), light);
        mix(c, between(v, 0.0), dark)
    })
}

fn charcoal(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let l = tones(w, 1.0 + (5.0 - v[7]) * 0.4);
    let mut edges = w.edges(0.8);
    blur::gaussian(&mut edges, w.w, w.h, v[6] * 0.35);
    let at = 0.15 + v[8] / 100.0 * 0.6;
    w.done(|i| {
        let line = hatch(w.place(i), 0, 14.0, 203) - 0.5;
        let tone = step(at - 0.28, at + 0.28, l[i] + line * 0.6);
        let bold = step(0.04, 0.22, edges[i] * (0.8 + v[6] * 0.2));
        between(v, tone * (1.0 - bold))
    })
}

fn chrome(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let l = tones(w, 1.0 + v[1] * 0.55 + (10.0 - v[0]) * 0.2);
    let turns = 1.4 + v[0] * 0.4;
    w.done(|i| {
        let [dx, dy] = slope(&l, w.w, w.h, i);
        let wave = (l[i] * turns * std::f32::consts::TAU + (dx + dy) * 30.0).sin();
        let shine = 0.5 + 0.5 * wave;
        [0.08 + 0.92 * shine * shine * (3.0 - 2.0 * shine); 3]
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    let w = || Work::new(image);
    Some(match kind {
        FxKind::BasRelief => bas_relief(&w(), v),
        FxKind::ChalkCharcoal => chalk_charcoal(&w(), v),
        FxKind::Charcoal => charcoal(&w(), v),
        FxKind::Chrome => chrome(&w(), v),
        _ => return None,
    })
}
