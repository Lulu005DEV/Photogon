//! Filter Gallery, Artistic: what is painted in daubs.

use super::kinds::FxKind;
use super::noisefn::fractal;
use super::paper::{self, Rgb, Work, light, mix, step, stepped, times};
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

static DRY_BRUSH: Spec = new(
    "Dry Brush",
    &[
        Param::int("Brush Size", 0, 10, 2),
        Param::int("Brush Detail", 0, 10, 8),
        Param::int("Texture", 1, 3, 1),
    ],
    30,
)
.tip("Daubs of nearly even color.");

static FRESCO: Spec = new(
    "Fresco",
    &[
        Param::int("Brush Size", 0, 10, 2),
        Param::int("Brush Detail", 0, 10, 8),
        Param::int("Texture", 1, 3, 1),
    ],
    30,
)
.tip("Short round daubs, coarse and dark at their edges.");

static DAUBS: Spec = new(
    "Paint Daubs",
    &[
        Param::int("Brush Size", 1, 50, 8),
        Param::int("Sharpness", 0, 40, 7),
        Param::choice(
            "Brush Type",
            &[
                "Simple",
                "Light Rough",
                "Dark Rough",
                "Wide Sharp",
                "Wide Blurry",
                "Sparkle",
            ],
            0,
        ),
    ],
    70,
)
.tip("Daubs of a chosen size, sharpened afterwards.");

static KNIFE: Spec = new(
    "Palette Knife",
    &[
        Param::int("Stroke Size", 1, 50, 25),
        Param::int("Stroke Detail", 1, 3, 3),
        Param::int("Softness", 0, 10, 0),
    ],
    70,
)
.tip("Thinly spread paint: large flat strokes.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    Some(match kind {
        FxKind::DryBrush => &DRY_BRUSH,
        FxKind::Fresco => &FRESCO,
        FxKind::PaintDaubs => &DAUBS,
        FxKind::PaletteKnife => &KNIFE,
        _ => return None,
    })
}

/// Dry Brush and Fresco: daubs in soft steps, a little uneven.
fn dry(w: &Work, v: &Values, dark: bool) -> Vec<[f32; 4]> {
    let flat = w.daubs(1 + v[0] as usize);
    let steps = 4.0 + v[1] * 1.6;
    let edges = w.edges(0.8 + v[0] * 0.2);
    w.done(|i| {
        let (x, y) = w.place(i);
        let c = mix(flat[i], stepped(flat[i], steps), 0.7);
        let rough = (random(x, y, 31) - 0.5) * 0.05 * v[2];
        let grain = (fractal(x as f32, y as f32, 5.0, 2, 32) - 0.5) * 0.12 * (v[2] - 0.6);
        let c = c.map(|p| p + rough + grain);
        if !dark {
            return c;
        }
        let l = light(c);
        let more = c.map(|p| (p - 0.5) * 1.35 + 0.5 - 0.06 * (1.0 - l));
        times(more, 1.0 - (edges[i] * 2.2).min(0.75))
    })
}

fn paint_daubs(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let kind = v[2] as usize;
    let wide = matches!(kind, 3 | 4);
    let radius = (v[0] * if wide { 0.9 } else { 0.5 }).round().max(1.0) as usize;
    let flat = w.daubs(radius);
    let smooth = paper::soft(&flat, w.w, w.h, 1.4);
    let sharp = v[1] / 40.0 * if kind == 3 { 5.0 } else { 3.0 };
    w.done(|i| {
        let (x, y) = w.place(i);
        let (c, s) = (flat[i], smooth[i]);
        if kind == 4 {
            return mix(c, s, 0.9);
        }
        let mut out: Rgb = std::array::from_fn(|k| c[k] + (c[k] - s[k]) * sharp);
        let n = random(x, y, 51) - 0.5;
        let l = light(out);
        let rough = match kind {
            1 => n * 0.35 * l,
            2 => n * 0.35 * (1.0 - l),
            5 => step(0.55, 0.9, l) * 0.35 + n * 0.12,
            _ => 0.0,
        };
        out = out.map(|p| p + rough);
        out
    })
}

fn knife(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let radius = (v[0] * 0.5).round().max(1.0) as usize;
    let flat = w.daubs(radius);
    let flat = paper::daubs(&flat, w.w, w.h, (radius / v[1].max(1.0) as usize).max(1));
    let flat = paper::soft(&flat, w.w, w.h, v[2] * 0.35);
    w.done(|i| flat[i])
}

pub(super) fn run(kind: FxKind, image: &Image, _: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    let w = || Work::new(image);
    Some(match kind {
        FxKind::DryBrush => dry(&w(), v, false),
        FxKind::Fresco => dry(&w(), v, true),
        FxKind::PaintDaubs => paint_daubs(&w(), v),
        FxKind::PaletteKnife => knife(&w(), v),
        _ => return None,
    })
}
