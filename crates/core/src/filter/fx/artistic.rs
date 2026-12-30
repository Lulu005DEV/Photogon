//! Filter Gallery, Artistic: the first eight.

use super::kinds::FxKind;
use super::noisefn::value;
use super::paper::{self, Rgb, Work, light, mix, step, stepped};
use super::spec::{Group, Param, Reach, Spec};
use super::util::random;
use super::{Ctx, Values};
use crate::filter::Image;

const fn new(name: &'static str, params: &'static [Param], reach: i32) -> Spec {
    Spec::new(name, Group::Artistic, params)
        .reach(Reach::Fixed(reach))
        .basic()
        .gallery()
}

static PENCIL: Spec = new(
    "Colored Pencil",
    &[
        Param::int("Pencil Width", 1, 24, 4),
        Param::int("Stroke Pressure", 0, 15, 8),
        Param::int("Paper Brightness", 0, 50, 25),
    ],
    30,
)
.tip("Hatches the colors onto paper; edges are pressed harder.");

static CUTOUT: Spec = new(
    "Cutout",
    &[
        Param::int("Number of Levels", 2, 8, 4),
        Param::int("Edge Simplicity", 0, 10, 4),
        Param::int("Edge Fidelity", 1, 3, 2),
    ],
    60,
)
.tip("The picture as pieces of colored paper: few levels of lightness with plain edges.");

static FILM_GRAIN: Spec = new(
    "Film Grain",
    &[
        Param::int("Grain", 0, 20, 4),
        Param::int("Highlight Area", 0, 20, 0),
        Param::int("Intensity", 0, 10, 10),
    ],
    0,
)
.tip("Even grain in shadows and midtones, and lighter highlights.");

static NEON: Spec = new(
    "Neon Glow",
    &[
        Param::red("Shadows", 0.0),
        Param::green(0.0),
        Param::blue(0.0),
        Param::red("Highlights", 1.0),
        Param::green(1.0),
        Param::blue(1.0),
        Param::int("Glow Size", -24, 24, 5),
        Param::int("Glow Brightness", 0, 50, 15),
        Param::red("Glow Color", 0.0),
        Param::green(0.2),
        Param::blue(1.0),
    ],
    80,
)
.palette()
.tip("The picture between two colors, with a glow of a third along its edges. A size below 0 puts the glow inside.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    Some(match kind {
        FxKind::ColoredPencil => &PENCIL,
        FxKind::Cutout => &CUTOUT,
        FxKind::FilmGrain => &FILM_GRAIN,
        FxKind::NeonGlow => &NEON,
        _ => return None,
    })
}

fn color(v: &[f32]) -> Rgb {
    [v[0], v[1], v[2]]
}

fn pencil(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let edges = w.edges(1.0);
    let (wide, press) = (v[0].max(1.0), v[1] / 15.0);
    let gray = 0.12 + v[2] / 50.0 * 0.86;
    let near = w.soft(wide * 0.25);
    w.done(|i| {
        let (x, y) = w.place(i);
        let (x, y) = (x as f32, y as f32);
        // Two layers of hatching that cross.
        let one = value((x + y) / wide, (x - y) / (wide * 8.0), 21);
        let two = value((x - y) / wide, (x + y) / (wide * 8.0), 22);
        let ink = 1.0 - light(near[i]);
        let cover = ink * 0.7 + press * 0.7 + edges[i] * 3.0 - one.min(two) * 1.1;
        mix([gray; 3], near[i], step(0.0, 0.55, cover))
    })
}

fn cutout(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let radius = 1 + (v[1] * 1.6) as usize + (3.0 - v[2]) as usize * 2;
    let once = w.daubs(radius);
    let twice = paper::daubs(&once, w.w, w.h, radius);
    // Softened before the steps are cut, so that their edges are curves.
    let calm = paper::soft(&twice, w.w, w.h, radius as f32 * 0.45);
    w.done(|i| stepped(calm[i], v[0]))
}

fn film_grain(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    w.done(|i| {
        let c = w.rgb[i];
        let l = light(c);
        let (x, y) = w.place(i);
        let bright = step(1.0 - v[1] / 20.0 - 0.02, 1.02, l) * v[2] / 10.0;
        let c = c.map(|p| p + (1.0 - p) * bright * 0.6);
        let noise = (random(x, y, 41) - 0.5) * v[0] / 20.0 * 0.9;
        let less = 1.0 - bright * v[2] / 10.0;
        c.map(|p| p + noise * less)
    })
}

fn neon(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let size = v[6];
    let l = w.lights();
    let mut wide = w.edges(0.8);
    crate::filter::blur::gaussian(&mut wide, w.w, w.h, size.abs() * 0.8 + 0.6);
    let gain = v[7] / 10.0 * (1.0 + size.abs() * 0.2);
    w.done(|i| {
        let base = mix(color(&v[0..3]), color(&v[3..6]), l[i]);
        let inner = if size < 0.0 { 1.0 - l[i] } else { 1.0 };
        let glow = (wide[i] * gain * inner).min(1.0);
        let c = color(&v[8..11]);
        std::array::from_fn(|k| 1.0 - (1.0 - base[k]) * (1.0 - c[k] * glow))
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    let w = || Work::new(image);
    Some(match kind {
        FxKind::ColoredPencil => pencil(&w(), v),
        FxKind::Cutout => cutout(&w(), v),
        FxKind::FilmGrain => film_grain(&w(), v),
        FxKind::NeonGlow => neon(&w(), v),
        _ => return None,
    })
}
