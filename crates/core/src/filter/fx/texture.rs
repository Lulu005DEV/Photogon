//! Filter Gallery, Texture: Grain and Texturizer; and Distort's Diffuse Glow,
//! Glass and Ocean Ripple.

use super::kinds::FxKind;
use super::noisefn::{fractal, value};
use super::paper::{Work, light, mix, step};
use super::spec::{Group, Param, Reach, Spec};
use super::surface::{SURFACE_PARAMS as T, shading, surface};
use super::util::random;
use super::{Ctx, Values};
use crate::filter::{Image, blur};

const fn new(name: &'static str, group: Group, params: &'static [Param], reach: i32) -> Spec {
    Spec::new(name, group, params)
        .reach(Reach::Fixed(reach))
        .basic()
        .gallery()
}

static GLOW: Spec = new(
    "Diffuse Glow",
    Group::Distort,
    &[
        Param::red("Glow color", 1.0),
        Param::green(1.0),
        Param::blue(1.0),
        Param::int("Graininess", 0, 10, 6),
        Param::int("Glow Amount", 0, 20, 10),
        Param::int("Clear Amount", 0, 20, 15),
    ],
    60,
)
.tip("A grainy glow spreads from the light parts.");

static GLASS: Spec = new(
    "Glass",
    Group::Distort,
    &[
        Param::int("Distortion", 0, 20, 5),
        Param::int("Smoothness", 1, 15, 3),
        Param::choice("Texture", &["Blocks", "Canvas", "Frosted", "Tiny Lens"], 2),
        Param::int("Scaling (%)", 50, 200, 100),
        Param::check("Invert", false),
    ],
    60,
)
.tip("The picture through a pane of uneven glass.");

static OCEAN: Spec = new(
    "Ocean Ripple",
    Group::Distort,
    &[
        Param::int("Ripple Size", 1, 15, 9),
        Param::int("Ripple Magnitude", 0, 20, 9),
    ],
    60,
)
.tip("The picture as if it lay under water.");

static GRAIN: Spec = new(
    "Grain",
    Group::Texture,
    &[
        Param::int("Intensity", 0, 100, 40),
        Param::int("Contrast", 0, 100, 50),
        Param::choice(
            "Grain Type",
            &[
                "Regular",
                "Soft",
                "Sprinkles",
                "Clumped",
                "Contrasty",
                "Enlarged",
                "Stippled",
                "Horizontal",
                "Vertical",
                "Speckle",
            ],
            0,
        ),
    ],
    0,
)
.tip("Ten kinds of grain.");

static TEXTURIZER: Spec = new("Texturizer", Group::Texture, &T, 2)
    .tip("Lays a surface under the picture and light on it.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    Some(match kind {
        FxKind::DiffuseGlow => &GLOW,
        FxKind::Glass => &GLASS,
        FxKind::OceanRipple => &OCEAN,
        FxKind::GrainTexture => &GRAIN,
        FxKind::Texturizer => &TEXTURIZER,
        _ => return None,
    })
}

fn glow(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let clear = v[5] / 20.0;
    let mut l: Vec<f32> = w.lights();
    l.iter_mut()
        .for_each(|l| *l = step(0.15 + clear * 0.6, 1.05, *l));
    blur::gaussian(&mut l, w.w, w.h, 6.0);
    w.done(|i| {
        let (x, y) = w.place(i);
        let grain = (random(x, y, 101) - 0.5) * v[3] / 10.0 * 0.5;
        let t = l[i] * v[4] / 7.0 + grain * (0.2 + l[i]);
        mix(w.rgb[i], [v[0], v[1], v[2]], t)
    })
}

fn glass(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let kind = v[2] as usize;
    let s = 100.0 / v[3].max(1.0);
    let smooth = 1.0 + v[1] * 0.35;
    let high = |x: f32, y: f32| match kind {
        0 | 3 => {
            let size = if kind == 0 { 22.0 } else { 9.0 };
            let (a, b) = (
                (x / size).rem_euclid(1.0) - 0.5,
                (y / size).rem_euclid(1.0) - 0.5,
            );
            (0.5 - (a * a + b * b)).max(0.0) * 2.0
        }
        1 => surface(2, x / smooth, y / smooth),
        _ => fractal(x, y, 3.0 * smooth, 2, 111) * 1.6,
    };
    let sign = if v[4] >= 0.5 { -1.0 } else { 1.0 };
    w.done(|i| {
        let (x, y) = w.place(i);
        let (x, y) = (x as f32 * s, y as f32 * s);
        let here = high(x, y);
        let (dx, dy) = (high(x + 1.0, y) - here, high(x, y + 1.0) - here);
        let by = sign * v[0] * 9.0 * if kind < 2 || kind == 3 { 1.6 } else { 1.0 };
        w.rgb[w.near(i, dx * by, dy * by)]
    })
}

fn ocean(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let size = 3.0 + v[0] * 1.6;
    w.done(|i| {
        let (x, y) = w.place(i);
        let n = |s| (fractal(x as f32, y as f32, size, 3, s) - 0.5) * v[1] * 3.4;
        w.rgb[w.near(i, n(121), n(122))]
    })
}

fn grain(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let (much, contrast) = (v[0] / 100.0, v[1] / 50.0);
    let kind = v[2] as usize;
    w.done(|i| {
        let (x, y) = w.place(i);
        let (fx, fy) = (x as f32, y as f32);
        let fine = |s| random(x, y, s) - 0.5;
        let c = w.rgb[i].map(|p| (p - 0.5) * (0.4 + contrast * 0.6) + 0.5);
        let l = light(c);
        let gray = |n: f32| c.map(|p| p + n * much * 1.3);
        match kind {
            1 => gray((value(fx / 1.6, fy / 1.6, 142) - 0.5) * 0.9),
            2 => {
                let on = random(x, y, 143) < much * 0.4;
                if on { mix(c, [1.0; 3], 0.85) } else { c }
            }
            3 => gray((fractal(fx, fy, 6.0, 2, 144) - 0.5) * 1.6),
            4 => gray(fine(145).signum() * 0.4),
            5 => gray(random(x.div_euclid(2), y.div_euclid(2), 146) - 0.5),
            6 => {
                let on = random(x, y, 147) < l + (0.5 - much) * 0.6;
                if on { [1.0; 3] } else { [0.0; 3] }
            }
            7 => gray(value(fx / 40.0, fy / 1.1, 148) - 0.5),
            8 => gray(value(fx / 1.1, fy / 40.0, 149) - 0.5),
            9 => gray(if random(x, y, 150) < 0.2 { -0.9 } else { 0.05 }),
            _ => {
                let n = [fine(151), fine(152), fine(153)];
                std::array::from_fn(|k| c[k] + n[k] * much * 1.3)
            }
        }
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    let w = || Work::new(image);
    Some(match kind {
        FxKind::DiffuseGlow => glow(&w(), v),
        FxKind::Glass => glass(&w(), v),
        FxKind::OceanRipple => ocean(&w(), v),
        FxKind::GrainTexture => grain(&w(), v),
        FxKind::Texturizer => {
            let w = w();
            w.done(|i| w.rgb[i].map(|p| p + shading(&v[..5], w.place(i))))
        }
        _ => return None,
    })
}
