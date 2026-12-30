//! Lighting Effects: one light shining on the picture, with the picture's own
//! brightness read as a bumpy surface.

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{bounded, luma, map};
use super::{Ctx, Values};
use crate::filter::Image;

static LIGHTING: Spec = Spec::new(
    "Lighting Effects",
    Group::Render,
    &[
        Param::choice("Light type", &["Spotlight", "Point light", "Directional"], 0),
        Param::red("Light color", 1.0),
        Param::green(1.0),
        Param::blue(0.95),
        Param::float("Intensity (%)", 0.0, 200.0, 80.0),
        Param::float("Cone angle (degrees)", 5.0, 85.0, 40.0),
        Param::float("Light X (%)", -50.0, 150.0, 30.0),
        Param::float("Light Y (%)", -50.0, 150.0, 20.0),
        Param::float("Light height (%)", 5.0, 300.0, 50.0),
        Param::float("Aim X (%)", 0.0, 100.0, 55.0),
        Param::float("Aim Y (%)", 0.0, 100.0, 60.0),
        Param::float("Ambient (%)", 0.0, 100.0, 15.0),
        Param::float("Bump height (%)", 0.0, 100.0, 25.0),
        Param::float("Gloss (%)", 0.0, 100.0, 30.0),
    ],
)
.reach(Reach::Fixed(1))
.basic()
.tip("One light only, placed with sliders (no on-canvas handles, no texture channels, no presets). The picture's brightness gives the surface its bumps.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    (kind == FxKind::LightingEffects).then_some(&LIGHTING)
}

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: V3) -> V3 {
    let n = dot(a, a).sqrt().max(1e-6);
    a.map(|c| c / n)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lighting(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let f = ctx.frame;
    let (fw, fh) = (f.w as f32, f.h as f32);
    let place = |x: f32, y: f32, z: f32| {
        [
            f.x as f32 + x / 100.0 * fw,
            f.y as f32 + y / 100.0 * fh,
            z / 100.0 * fw,
        ]
    };
    let (kind, colour, gain) = (v[0] as usize, [v[1], v[2], v[3]], v[4] / 100.0 * 1.6);
    let lamp = place(v[6], v[7], v[8]);
    let aim = unit(sub(place(v[9], v[10], 0.0), lamp));
    let (outer, inner) = (v[5].to_radians().cos(), (v[5] * 0.6).to_radians().cos());
    let (ambient, bump, gloss) = (v[11] / 100.0, v[12] / 100.0 * 8.0, v[13] / 100.0);
    let range = fw.hypot(fh).max(1.0) * 0.9;
    map(image, |x, y| {
        let p = image.at(x, y);
        let l = |dx, dy| luma(image.at(x + dx, y + dy));
        let slope = (
            (l(1, 0) - l(-1, 0)) * 0.5 * bump,
            (l(0, 1) - l(0, -1)) * 0.5 * bump,
        );
        let normal = unit([-slope.0, -slope.1, 1.0]);
        let here = [
            (image.rect.x as isize + x) as f32 + 0.5,
            (image.rect.y as isize + y) as f32 + 0.5,
            0.0,
        ];
        let (to_lamp, reach) = if kind == 2 {
            (unit(aim.map(|c| -c)), 1.0)
        } else {
            let d = sub(lamp, here);
            (unit(d), 1.0 / (1.0 + (dot(d, d).sqrt() / range).powi(2)))
        };
        let cone = if kind == 0 {
            smooth(outer, inner, -dot(to_lamp, aim))
        } else {
            1.0
        };
        let strength = reach * cone;
        let diffuse = dot(normal, to_lamp).max(0.0) * strength;
        let halfway = unit([to_lamp[0], to_lamp[1], to_lamp[2] + 1.0]);
        let shine = dot(normal, halfway).max(0.0).powf(8.0 + gloss * 60.0) * gloss * strength;
        let lit: [f32; 3] = std::array::from_fn(|c| {
            p[c] * (ambient + diffuse * gain * colour[c]) + shine * gain * colour[c] * p[3]
        });
        bounded([lit[0], lit[1], lit[2], p[3]])
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    (kind == FxKind::LightingEffects).then(|| lighting(image, ctx, v))
}
