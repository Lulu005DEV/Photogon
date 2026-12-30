//! Filter Gallery, Brush Strokes.

use super::kinds::FxKind;
use super::noisefn::value;
use super::paper::{self, Rgb, Work, light, mix, step, strokes, times};
use super::spec::{Group, Param, Reach, Spec};
use super::{Ctx, Values};
use crate::filter::{Image, blur};

const fn new(name: &'static str, params: &'static [Param], reach: i32) -> Spec {
    Spec::new(name, Group::Strokes, params)
        .reach(Reach::Fixed(reach))
        .basic()
        .gallery()
}

static ACCENTED: Spec = new(
    "Accented Edges",
    &[
        Param::int("Edge Width", 1, 14, 2),
        Param::int("Edge Brightness", 0, 50, 38),
        Param::int("Smoothness", 1, 15, 5),
    ],
    30,
)
.tip("Edges like white chalk when bright, like black ink when dark.");

static ANGLED: Spec = new(
    "Angled Strokes",
    &[
        Param::int("Direction Balance", 0, 100, 50),
        Param::int("Stroke Length", 3, 50, 15),
        Param::int("Sharpness", 0, 10, 3),
    ],
    55,
)
.tip("Diagonal strokes: one way in the light parts, the other way in the dark ones.");

static CROSSHATCH: Spec = new(
    "Crosshatch",
    &[
        Param::int("Stroke Length", 3, 50, 9),
        Param::int("Sharpness", 0, 20, 6),
        Param::int("Strength", 1, 3, 1),
    ],
    55,
)
.tip("Pencil hatching both ways, in the colors of the picture.");

static DARK: Spec = new(
    "Dark Strokes",
    &[
        Param::int("Balance", 0, 10, 5),
        Param::int("Black Intensity", 0, 10, 6),
        Param::int("White Intensity", 0, 10, 2),
    ],
    30,
)
.tip("Short dark strokes in the shadows, long white ones in the light.");

static INK: Spec = new(
    "Ink Outlines",
    &[
        Param::int("Stroke Length", 1, 50, 4),
        Param::int("Dark Intensity", 0, 50, 20),
        Param::int("Light Intensity", 0, 50, 10),
    ],
    55,
)
.tip("Fine lines of ink over the picture.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    Some(match kind {
        FxKind::AccentedEdges => &ACCENTED,
        FxKind::AngledStrokes => &ANGLED,
        FxKind::Crosshatch => &CROSSHATCH,
        FxKind::DarkStrokes => &DARK,
        FxKind::InkOutlines => &INK,
        _ => return None,
    })
}

fn accented(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let smooth = w.soft(v[2] * 0.12);
    let mut edges = w.edges(0.5 + v[2] * 0.2);
    blur::gaussian(&mut edges, w.w, w.h, v[0] * 0.3);
    let to = v[1] / 25.0 - 1.0;
    w.done(|i| {
        let e = (edges[i] * (2.0 + v[0] * 0.5)).min(1.0);
        let c = smooth[i];
        let aim = c.map(|p| {
            if to > 0.0 {
                (p * 2.0 + 0.25).min(1.0)
            } else {
                0.0
            }
        });
        mix(c, aim, e * to.abs().max(0.05))
    })
}

fn sharper(w: &Work, c: &[Rgb], by: f32) -> Vec<Rgb> {
    let s = paper::soft(c, w.w, w.h, 1.0);
    let more = |(c, s): (&Rgb, &Rgb)| std::array::from_fn(|k| c[k] + (c[k] - s[k]) * by);
    c.iter().zip(&s).map(more).collect()
}

fn angled(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let up = sharper(w, &strokes(w, &w.rgb, 45.0, v[1]), v[2] * 0.4);
    let down = sharper(w, &strokes(w, &w.rgb, -45.0, v[1]), v[2] * 0.4);
    let mut l = w.lights();
    blur::gaussian(&mut l, w.w, w.h, 2.0);
    let at = 1.0 - v[0] / 100.0;
    w.done(|i| mix(up[i], down[i], step(at - 0.12, at + 0.12, 1.0 - l[i])))
}

fn crosshatch(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let mut c = w.rgb.clone();
    for _ in 0..v[2] as usize {
        let up = strokes(w, &c, 45.0, v[0]);
        let down = strokes(w, &c, -45.0, v[0]);
        // Whichever stroke is further from the average shows.
        c = up
            .iter()
            .zip(&down)
            .zip(&c)
            .map(|((a, b), c)| {
                let l = light(*c);
                let pick = (light(*a) - l).abs() > (light(*b) - l).abs();
                mix(*c, if pick { *a } else { *b }, 0.85)
            })
            .collect();
    }
    let c = sharper(w, &c, v[1] * 0.35);
    w.done(|i| {
        let (x, y) = w.place(i);
        let line = value((x + y) as f32 / 1.6, (x - y) as f32 / 14.0, 91).min(value(
            (x - y) as f32 / 1.6,
            (x + y) as f32 / 14.0,
            92,
        ));
        c[i].map(|p| p * (0.93 + 0.16 * line))
    })
}

fn dark(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let short = strokes(w, &w.rgb, 45.0, 9.0);
    let long = strokes(w, &w.rgb, -45.0, 21.0);
    let at = 0.2 + v[0] * 0.06;
    w.done(|i| {
        let l = light(w.rgb[i]);
        let t = step(at - 0.18, at + 0.18, l);
        let c = mix(short[i], long[i], t);
        let (x, y) = w.place(i);
        let line = value((x + y) as f32 / 2.0, (x - y) as f32 / 9.0, 93);
        let black = v[1] / 10.0 * (1.0 - t) * (0.55 + 0.6 * line);
        let white = v[2] / 10.0 * t * 0.6;
        c.map(|p| p * (1.0 - black.min(1.0)) + (1.0 - p) * white)
    })
}

fn ink(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let c = strokes(w, &w.rgb, 45.0, v[0]);
    let edges = w.edges(0.8);
    w.done(|i| {
        let line = step(0.05, 0.28, edges[i]) * (0.35 + v[1] / 50.0);
        let l = light(c[i]);
        let c = c[i].map(|p| p * (1.0 - (1.0 - l) * v[1] / 90.0) + l * v[2] / 160.0);
        times(c, 1.0 - line.min(0.95))
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    let w = || Work::new(image);
    Some(match kind {
        FxKind::AccentedEdges => accented(&w(), v),
        FxKind::AngledStrokes => angled(&w(), v),
        FxKind::Crosshatch => crosshatch(&w(), v),
        FxKind::DarkStrokes => dark(&w(), v),
        FxKind::InkOutlines => ink(&w(), v),
        _ => return None,
    })
}
