//! Lens, Shape and Radial blur.

use super::kinds::FxKind;
use super::shape_blur::average;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{Mix, bilinear};
use super::{Ctx, Values, shapes};
use crate::filter::Image;

static LENS: Spec = Spec::new(
    "Lens Blur",
    Group::Blur,
    &[
        Param::log("Radius (px)", 1.0, 60.0, 8.0),
        Param::choice("Aperture", shapes::NAMES, 5),
        Param::angle("Rotation", 0.0),
        Param::float("Highlight boost", 0.0, 100.0, 40.0),
        Param::float("Highlight threshold %", 0.0, 99.0, 80.0),
    ],
)
.reach(Reach::Setting(0, 1.3))
.spreads()
.tip("Blurs with an aperture shape. Bright spots grow into bokeh discs. There is no depth map: the blur is the same everywhere.");

static SHAPE: Spec = Spec::new(
    "Shape Blur",
    Group::Blur,
    &[
        Param::log("Radius (px)", 2.0, 100.0, 12.0),
        Param::choice("Shape", shapes::NAMES, 8),
        Param::angle("Rotation", 0.0),
    ],
)
.reach(Reach::Setting(0, 1.3))
.spreads()
.tip("Blurs with the chosen shape as the kernel.");

static RADIAL: Spec = Spec::new(
    "Radial Blur",
    Group::Blur,
    &[
        Param::float("Amount", 1.0, 100.0, 10.0),
        Param::choice("Method", &["Spin", "Zoom"], 0),
        Param::float("Center X %", 0.0, 100.0, 50.0),
        Param::float("Center Y %", 0.0, 100.0, 50.0),
        Param::choice("Quality", &["Draft", "Good", "Best"], 1),
    ],
)
.reach(Reach::Whole)
.spreads()
.tip("Spin blurs around a center; Zoom streaks toward it. The center is a percentage of the filtered area.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::LensBlur => Some(&LENS),
        FxKind::ShapeBlur => Some(&SHAPE),
        FxKind::RadialBlur => Some(&RADIAL),
        _ => None,
    }
}

fn lens(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let sides = v[1] as usize;
    let bright = (v[3], v[4] / 100.0);
    average(image, sides, v[2].to_radians(), v[0], bright)
}

fn shape(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    average(image, v[1] as usize, v[2].to_radians(), v[0], (0.0, 1.0))
}

fn radial(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let r = ctx.frame;
    let cx = (r.x - image.rect.x) as f32 + r.w as f32 * v[2] / 100.0;
    let cy = (r.y - image.rect.y) as f32 + r.h as f32 * v[3] / 100.0;
    let steps = [12usize, 32, 96][(v[4] as usize).min(2)];
    let zoom = v[1] >= 0.5;
    let span = if zoom {
        v[0] / 200.0
    } else {
        v[0].to_radians()
    };
    super::util::map(image, |x, y| {
        let (dx, dy) = (x as f32 - cx, y as f32 - cy);
        let mut mix = Mix::default();
        for s in 0..steps {
            let t = s as f32 / (steps - 1) as f32 - if zoom { 0.0 } else { 0.5 };
            let (sx, sy) = if zoom {
                (cx + dx * (1.0 - span * t), cy + dy * (1.0 - span * t))
            } else {
                let (sin, cos) = (span * t).sin_cos();
                (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
            };
            mix.add(bilinear(image, sx, sy), 1.0);
        }
        mix.done(image.at(x, y))
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::LensBlur => Some(lens(image, v)),
        FxKind::ShapeBlur => Some(shape(image, v)),
        FxKind::RadialBlur => Some(radial(image, ctx, v)),
        _ => None,
    }
}
