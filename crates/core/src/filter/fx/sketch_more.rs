//! Filter Gallery, Sketch: from Note Paper on.

use super::kinds::FxKind;
use super::noisefn::{fractal, value};
use super::paper::{Work, mix, slope, step};
use super::sketch::{INK, between, drawing, new, tones};
use super::spec::{Param, Spec};
use super::surface::{LIGHTS, toward};
use super::util::random;
use super::{Ctx, Values};
use crate::filter::{Image, blur};

static NOTE_PAPER: Spec = drawing!(
    "Note Paper",
    12,
    [
        Param::int("Image Balance", 0, 50, 25),
        Param::int("Graininess", 0, 20, 10),
        Param::int("Relief", 0, 25, 11),
    ],
    "Dark parts pressed into handmade paper."
);

static PHOTOCOPY: Spec = drawing!(
    "Photocopy",
    40,
    [
        Param::int("Detail", 1, 24, 7),
        Param::int("Darkness", 1, 50, 8),
    ],
    "As copied: large dark parts copy only at their edges."
);

static PLASTER: Spec = drawing!(
    "Plaster",
    40,
    [
        Param::int("Image Balance", 0, 50, 20),
        Param::int("Smoothness", 1, 15, 2),
        Param::choice("Light", LIGHTS, 4),
    ],
    "Molded from plaster and colored: dark parts are raised."
);

static RETICULATION: Spec = drawing!(
    "Reticulation",
    4,
    [
        Param::int("Density", 0, 50, 12),
        Param::int("Foreground Level", 0, 50, 40),
        Param::int("Background Level", 0, 50, 5),
    ],
    "Film whose layer shrank: clumped shadows, grainy light."
);

static STAMP: Spec = drawing!(
    "Stamp",
    60,
    [
        Param::int("Light/Dark Balance", 0, 50, 25),
        Param::int("Smoothness", 1, 50, 5),
    ],
    "As printed with a rubber stamp."
);

static TORN_EDGES: Spec = drawing!(
    "Torn Edges",
    30,
    [
        Param::int("Image Balance", 0, 50, 25),
        Param::int("Smoothness", 1, 15, 11),
        Param::int("Contrast", 1, 25, 17),
    ],
    "Two torn sheets of paper."
);

static WATER_PAPER: Spec = new(
    "Water Paper",
    &[
        Param::int("Fiber Length", 3, 50, 15),
        Param::int("Brightness", 0, 100, 60),
        Param::int("Contrast", 0, 100, 80),
    ],
    55,
)
.tip("Colors that run along the fibers of damp paper.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    Some(match kind {
        FxKind::NotePaper => &NOTE_PAPER,
        FxKind::Photocopy => &PHOTOCOPY,
        FxKind::Plaster => &PLASTER,
        FxKind::Reticulation => &RETICULATION,
        FxKind::Stamp => &STAMP,
        FxKind::TornEdges => &TORN_EDGES,
        FxKind::WaterPaper => &WATER_PAPER,
        _ => return None,
    })
}

fn note_paper(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let mut l = tones(w, 1.2);
    let at = v[6] / 50.0;
    l.iter_mut()
        .for_each(|l| *l = step(at - 0.02, at + 0.02, *l));
    blur::gaussian(&mut l, w.w, w.h, 0.9);
    w.done(|i| {
        let (x, y) = w.place(i);
        let [dx, dy] = slope(&l, w.w, w.h, i);
        let grain = (value(x as f32 / 1.4, y as f32 / 1.4, 211) - 0.5) * v[7] / 20.0 * 0.45;
        let c = between(v, 0.35 + 0.55 * l[i]);
        c.map(|p| p + grain + (dx + dy) * v[8] * 0.05)
    })
}

fn photocopy(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let near = tones(w, 0.5);
    let wide = tones(w, 1.0 + v[6] * 0.55);
    let gain = 4.0 + v[7] * 0.7;
    w.done(|i| {
        // Darker than its surroundings, as a copier sees it.
        let dark = ((wide[i] - near[i] - 0.01) * gain).clamp(0.0, 1.0);
        between(v, 1.0 - dark)
    })
}

fn plaster(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let mut l = tones(w, 1.0 + v[7] * 0.4);
    let at = v[6] / 50.0;
    l.iter_mut()
        .for_each(|l| *l = step(at - 0.12, at + 0.12, *l));
    blur::gaussian(&mut l, w.w, w.h, 1.0 + v[7] * 0.3);
    let [lx, ly] = toward(v[8]);
    w.done(|i| {
        let [dx, dy] = slope(&l, w.w, w.h, i);
        // Dark is high, so its sides face away from where it gets lighter.
        let lit = (dx * lx + dy * ly) * 3.0;
        let c = between(v, 0.12 + 0.76 * l[i]);
        c.map(|p| p + lit)
    })
}

fn reticulation(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let l = w.lights();
    let size = 1.2 + (50.0 - v[6]) * 0.03;
    w.done(|i| {
        let (x, y) = w.place(i);
        let n = value(x as f32 / size, y as f32 / size, 221) * 0.7 + random(x, y, 222) * 0.3;
        let low = v[7] / 50.0 * 0.62;
        let high = 1.0 - v[8] / 50.0 * 0.62;
        let t = (l[i] * 1.1 - 0.05 + (n - 0.5) * 1.1).clamp(0.0, 1.0);
        between(v, step(low - 0.35, high + 0.05, t))
    })
}

fn stamp(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let l = tones(w, 0.5 + v[7] * 0.35);
    let at = v[6] / 50.0;
    w.done(|i| between(v, step(at - 0.03, at + 0.03, l[i])))
}

fn torn(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let l = tones(w, 1.0 + v[7] * 0.12);
    let (at, wide) = (v[6] / 50.0, 0.32 / v[8].max(1.0) + 0.01);
    let rough = (16.0 - v[7]) * 0.02;
    w.done(|i| {
        let (x, y) = w.place(i);
        let n = fractal(x as f32, y as f32, 5.0, 3, 231) - 0.5 + (random(x, y, 232) - 0.5) * 0.4;
        between(v, step(at - wide, at + wide, l[i] + n * rough))
    })
}

fn water_paper(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let across = super::paper::strokes(w, &w.rgb, 0.0, v[0]);
    let down = super::paper::strokes(w, &w.rgb, 90.0, v[0]);
    let gain = 0.4 + v[2] / 80.0 * 0.75;
    w.done(|i| {
        let (x, y) = w.place(i);
        let (fx, fy) = (x as f32, y as f32);
        let (a, b) = (value(fx / v[0], fy, 241), value(fx, fy / v[0], 242));
        let c = mix(across[i], down[i], step(-0.25, 0.25, a - b));
        let fiber = (a.max(b) - 0.6) * 0.3;
        c.map(|p| (p - 0.5) * gain + 0.5 + (v[1] - 50.0) / 160.0 + fiber)
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    let w = || Work::new(image);
    Some(match kind {
        FxKind::NotePaper => note_paper(&w(), v),
        FxKind::Photocopy => photocopy(&w(), v),
        FxKind::Plaster => plaster(&w(), v),
        FxKind::Reticulation => reticulation(&w(), v),
        FxKind::Stamp => stamp(&w(), v),
        FxKind::TornEdges => torn(&w(), v),
        FxKind::WaterPaper => water_paper(&w(), v),
        _ => return None,
    })
}
