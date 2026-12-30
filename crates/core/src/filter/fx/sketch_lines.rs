//! Filter Gallery, Sketch: what is drawn in lines and dots.

use super::kinds::FxKind;
use super::paper::{Work, mix, step};
use super::sketch::{DIRECTIONS, INK, between, drawing, hatch, new, tones};
use super::spec::{Param, Spec};
use super::surface::{SURFACE_PARAMS as T, shading};
use super::{Ctx, Values};
use crate::filter::Image;

static CONTE: Spec = drawing!(
    "Conté Crayon",
    20,
    [
        Param::int("Foreground Level", 1, 15, 11),
        Param::int("Background Level", 1, 15, 7),
        T[0],
        T[1],
        T[2],
        T[3],
        T[4],
    ],
    "Dense dark and light crayon on rough paper."
);

static GRAPHIC_PEN: Spec = drawing!(
    "Graphic Pen",
    20,
    [
        Param::int("Stroke Length", 1, 15, 15),
        Param::int("Light/Dark Balance", 0, 100, 50),
        Param::choice("Stroke Direction", DIRECTIONS, 0),
    ],
    "Fine lines of ink, all in one direction."
);

static HALFTONE: Spec = drawing!(
    "Halftone Pattern",
    2,
    [
        Param::int("Size", 1, 12, 1),
        Param::int("Contrast", 0, 50, 5),
        Param::choice("Pattern Type", &["Circle", "Dot", "Line"], 1),
    ],
    "A printed screen that keeps the tones."
);

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    Some(match kind {
        FxKind::ConteCrayon => &CONTE,
        FxKind::GraphicPen => &GRAPHIC_PEN,
        FxKind::HalftonePattern => &HALFTONE,
        _ => return None,
    })
}

fn conte(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let l = tones(w, 0.8);
    w.done(|i| {
        let at = w.place(i);
        let grain = shading(&v[8..13], at);
        let dark = step(0.0, 0.5, v[6] / 15.0 * 0.62 - l[i] + grain * 0.5);
        let light = step(0.0, 0.5, l[i] - (1.0 - v[7] / 15.0 * 0.62) - grain * 0.5);
        let c = mix([0.55 + grain * 0.4; 3], between(v, 1.0), light);
        mix(c, between(v, 0.0), dark)
    })
}

fn graphic_pen(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let l = tones(w, 0.6);
    let shift = (v[7] - 50.0) / 100.0;
    w.done(|i| {
        let line = hatch(w.place(i), v[8] as usize, v[6] * 1.3, 204);
        between(v, step(-0.05, 0.05, l[i] - shift - 0.2 - line * 0.6))
    })
}

fn halftone(w: &Work, v: &Values, frame: crate::geom::IRect) -> Vec<[f32; 4]> {
    let size = 2.0 + v[6] * 2.0;
    let gain = 1.0 + v[7] * 0.16;
    let middle = [
        frame.x as f32 + frame.w as f32 * 0.5,
        frame.y as f32 + frame.h as f32 * 0.5,
    ];
    let l = w.lights();
    w.done(|i| {
        let (x, y) = w.place(i);
        let (x, y) = (x as f32, y as f32);
        let wave = |t: f32| 0.5 + 0.5 * (t * std::f32::consts::TAU / size).sin();
        let screen = match v[8] as usize {
            0 => wave((x - middle[0]).hypot(y - middle[1])),
            1 => 0.5 * (wave((x + y) * 0.71) + wave((x - y) * 0.71)),
            _ => wave(y),
        };
        between(v, (l[i] + screen - 1.0) * gain + 0.5)
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    let w = || Work::new(image);
    Some(match kind {
        FxKind::ConteCrayon => conte(&w(), v),
        FxKind::GraphicPen => graphic_pen(&w(), v),
        FxKind::HalftonePattern => halftone(&w(), v, ctx.frame),
        _ => return None,
    })
}
