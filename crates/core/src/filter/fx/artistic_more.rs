//! Filter Gallery, Artistic: from Plastic Wrap on, and Glowing Edges.

use super::kinds::FxKind;
use super::noisefn::{fractal, value};
use super::paper::{self, Work, light, mix, slope, step, stepped, times};
use super::spec::{Group, Param, Reach, Spec};
use super::surface::{SURFACE_PARAMS as T, shading};
use super::{Ctx, Values};
use crate::filter::{Image, blur};

const fn new(name: &'static str, params: &'static [Param], reach: i32) -> Spec {
    Spec::new(name, Group::Artistic, params)
        .reach(Reach::Fixed(reach))
        .basic()
        .gallery()
}

static PLASTIC: Spec = new(
    "Plastic Wrap",
    &[
        Param::int("Highlight Strength", 0, 20, 15),
        Param::int("Detail", 1, 15, 9),
        Param::int("Smoothness", 1, 15, 7),
    ],
    40,
)
.tip("Shiny plastic over the picture: white light where its forms are steep.");

static POSTER: Spec = new(
    "Poster Edges",
    &[
        Param::int("Edge Thickness", 0, 10, 2),
        Param::int("Edge Intensity", 0, 10, 1),
        Param::int("Posterization", 0, 6, 2),
    ],
    20,
)
.tip("Fewer steps of color, and dark lines along the edges.");

static PASTELS: Spec = new(
    "Rough Pastels",
    &[
        Param::int("Stroke Length", 0, 40, 6),
        Param::int("Stroke Detail", 1, 20, 4),
        T[0],
        T[1],
        Param::int("Relief", 0, 50, 20),
        T[3],
        T[4],
    ],
    45,
)
.tip("Strokes of chalk on a rough ground.");

static SMUDGE: Spec = new(
    "Smudge Stick",
    &[
        Param::int("Stroke Length", 0, 10, 2),
        Param::int("Highlight Area", 0, 20, 0),
        Param::int("Intensity", 0, 10, 10),
    ],
    30,
)
.tip("Short strokes smear the dark parts; light parts get lighter.");

static SPONGE: Spec = new(
    "Sponge",
    &[
        Param::int("Brush Size", 0, 10, 2),
        Param::int("Definition", 0, 25, 12),
        Param::int("Smoothness", 1, 15, 5),
    ],
    40,
)
.tip("Blots as from a wet sponge.");

static UNDER: Spec = new(
    "Underpainting",
    &[
        Param::int("Brush Size", 0, 40, 6),
        Param::int("Texture Coverage", 0, 40, 16),
        T[0],
        T[1],
        T[2],
        T[3],
        T[4],
    ],
    60,
)
.tip("A soft version of the picture painted on a rough ground.");

static WATERCOLOR: Spec = new(
    "Watercolor",
    &[
        Param::int("Brush Detail", 1, 14, 9),
        Param::int("Shadow Intensity", 0, 10, 1),
        Param::int("Texture", 1, 3, 1),
    ],
    40,
)
.tip("Simple washes that dry darker at their edges.");

static GLOWING: Spec = Spec::new(
    "Glowing Edges",
    Group::Stylise,
    &[
        Param::int("Edge Width", 1, 14, 2),
        Param::int("Edge Brightness", 0, 20, 6),
        Param::int("Smoothness", 1, 15, 5),
    ],
)
.reach(Reach::Fixed(40))
.basic()
.gallery()
.tip("The edges of the picture in light on black.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    Some(match kind {
        FxKind::PlasticWrap => &PLASTIC,
        FxKind::PosterEdges => &POSTER,
        FxKind::RoughPastels => &PASTELS,
        FxKind::SmudgeStick => &SMUDGE,
        FxKind::SpongePaint => &SPONGE,
        FxKind::Underpainting => &UNDER,
        FxKind::Watercolor => &WATERCOLOR,
        FxKind::GlowingEdges => &GLOWING,
        _ => return None,
    })
}

fn plastic(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let mut l = w.lights();
    blur::gaussian(&mut l, w.w, w.h, 0.8 + v[2] * 0.3 + (15.0 - v[1]) * 0.25);
    w.done(|i| {
        let [dx, dy] = slope(&l, w.w, w.h, i);
        let steep = (dx * dx + dy * dy).sqrt() * (6.0 + v[1]);
        // Light from the top left, thrown back in narrow bands.
        let facing = (-(dx + dy) * (10.0 + v[1] * 2.0) + l[i] * 9.0).sin();
        let shine = step(0.35, 1.0, facing) * step(0.05, 0.5, steep);
        let c = times(w.rgb[i], 1.0 - 0.12 * v[0] / 20.0);
        c.map(|p| p + (1.0 - p) * shine * v[0] / 20.0)
    })
}

fn poster(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let mut edges = w.edges(0.6 + v[0] * 0.25);
    blur::gaussian(&mut edges, w.w, w.h, v[0] * 0.25);
    let steps = 14.0 - v[2] * 1.8;
    w.done(|i| {
        let c = mix(w.rgb[i], stepped(w.rgb[i], steps), 0.35 + v[2] * 0.1);
        let line = step(0.04, 0.3, edges[i] * (0.6 + v[1] * 0.35));
        times(c, 1.0 - line * (0.75 + v[1] * 0.025))
    })
}

fn pastels(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let drawn = paper::strokes(w, &w.rgb, 45.0, 1.0 + v[0]);
    let fine = 1.5 + 12.0 / v[1].max(1.0);
    w.done(|i| {
        let (x, y) = w.place(i);
        let line = value((x + y) as f32 / fine, (x - y) as f32 / (fine * 9.0), 61) - 0.5;
        let c = drawn[i].map(|p| (p - 0.5) * 1.15 + 0.5 + line * 0.22);
        c.map(|p| p + shading(&v[2..7], (x, y)))
    })
}

fn smudge(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let drawn = paper::strokes(w, &w.rgb, 45.0, 1.0 + v[0] * 2.4);
    w.done(|i| {
        let l = light(w.rgb[i]);
        let c = mix(drawn[i], w.rgb[i], step(0.55, 0.95, l));
        let bright = step(0.95 - v[1] / 26.0, 1.05, l) * v[2] / 10.0;
        c.map(|p| (p + (p * p - p * 0.6).max(0.0) * 0.4) + (1.0 - p) * bright)
    })
}

fn sponge(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let flat = w.daubs(1 + v[0] as usize + v[2] as usize / 3);
    let size = 3.0 + v[0] * 2.5;
    w.done(|i| {
        let (x, y) = w.place(i);
        let n = fractal(x as f32, y as f32, size, 3, 71) - 0.5;
        let blot = step(-0.16, 0.16, n) - 0.5;
        flat[i].map(|p| p + blot * v[1] / 25.0 * 0.5)
    })
}

fn under(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let flat = w.daubs(1 + v[0] as usize / 2);
    let flat = paper::soft(&flat, w.w, w.h, v[0] * 0.12);
    w.done(|i| {
        let at = w.place(i);
        let more = 0.4 + v[1] / 40.0 * 1.6;
        flat[i].map(|p| p * 0.96 + shading(&v[2..7], at) * more * 1.6)
    })
}

fn watercolor(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let radius = 1 + (14.0 - v[0]) as usize / 2;
    let flat = paper::daubs(&w.daubs(radius), w.w, w.h, radius);
    let lights: Vec<f32> = flat.iter().map(|c| light(*c)).collect();
    let mut edges = paper::edges(&lights, w.w, w.h);
    blur::gaussian(&mut edges, w.w, w.h, 0.8);
    w.done(|i| {
        let (x, y) = w.place(i);
        let c = flat[i];
        let l = light(c);
        // Water carries color to the edge of a wash, and dark parts deepen.
        let rim = (edges[i] * 1.6).min(0.5);
        let deep = v[1] / 10.0 * (1.0 - l) * 0.8 + (1.0 - l) * 0.12;
        let wash = (fractal(x as f32, y as f32, 26.0, 3, 81) - 0.5) * 0.12 * v[2];
        let strong = c.map(|p| l + (p - l) * 1.25);
        strong.map(|p| p * (1.0 - rim) * (1.0 - deep) + wash * l)
    })
}

fn glowing(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let smooth = w.soft(0.4 + v[2] * 0.3);
    let planes: Vec<Vec<f32>> = (0..3)
        .map(|c| {
            let plane: Vec<f32> = smooth.iter().map(|p| p[c]).collect();
            let mut e = paper::edges(&plane, w.w, w.h);
            blur::gaussian(&mut e, w.w, w.h, (v[0] - 1.0) * 0.35);
            e
        })
        .collect();
    let gain = 0.6 + v[1] * (0.6 + v[2] * 0.12 + v[0] * 0.12);
    w.done(|i| {
        [
            planes[0][i] * gain,
            planes[1][i] * gain,
            planes[2][i] * gain,
        ]
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    let w = || Work::new(image);
    Some(match kind {
        FxKind::PlasticWrap => plastic(&w(), v),
        FxKind::PosterEdges => poster(&w(), v),
        FxKind::RoughPastels => pastels(&w(), v),
        FxKind::SmudgeStick => smudge(&w(), v),
        FxKind::SpongePaint => sponge(&w(), v),
        FxKind::Underpainting => under(&w(), v),
        FxKind::Watercolor => watercolor(&w(), v),
        FxKind::GlowingEdges => glowing(&w(), v),
        _ => return None,
    })
}
