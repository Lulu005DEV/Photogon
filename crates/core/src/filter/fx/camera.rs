//! Camera Raw Filter (basic): the usual develop sliders on the layer's own
//! pixels, in one dialog. It does not read raw files and has no masks,
//! profiles or presets.

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{bounded, map};
use super::{Ctx, Values, camera_mix as mix};
use crate::filter::{Image, sharpen};

static CAMERA: Spec = Spec::new(
    "Camera Raw Filter",
    Group::Camera,
    &[
        Param::float("Temperature", -100.0, 100.0, 0.0),
        Param::float("Tint", -100.0, 100.0, 0.0),
        Param::float("Exposure (stops)", -5.0, 5.0, 0.0),
        Param::float("Contrast", -100.0, 100.0, 0.0),
        Param::float("Highlights", -100.0, 100.0, 0.0),
        Param::float("Shadows", -100.0, 100.0, 0.0),
        Param::float("Whites", -100.0, 100.0, 0.0),
        Param::float("Blacks", -100.0, 100.0, 0.0),
        Param::float("Texture", -100.0, 100.0, 0.0),
        Param::float("Clarity", -100.0, 100.0, 0.0),
        Param::float("Vibrance", -100.0, 100.0, 0.0),
        Param::float("Saturation", -100.0, 100.0, 0.0),
        Param::float("Sharpening", 0.0, 150.0, 0.0),
        Param::float("Noise reduction", 0.0, 100.0, 0.0),
        Param::float("Vignette", -100.0, 100.0, 0.0),
        Param::float("Dehaze", -100.0, 100.0, 0.0),
        Param::float("Curve highlights", -100.0, 100.0, 0.0),
        Param::float("Curve lights", -100.0, 100.0, 0.0),
        Param::float("Curve darks", -100.0, 100.0, 0.0),
        Param::float("Curve shadows", -100.0, 100.0, 0.0),
        Param::float("Grain", 0.0, 100.0, 0.0),
        Param::float("Red hue", -100.0, 100.0, 0.0),
        Param::float("Red saturation", -100.0, 100.0, 0.0),
        Param::float("Red luminance", -100.0, 100.0, 0.0),
        Param::float("Orange hue", -100.0, 100.0, 0.0),
        Param::float("Orange saturation", -100.0, 100.0, 0.0),
        Param::float("Orange luminance", -100.0, 100.0, 0.0),
        Param::float("Yellow hue", -100.0, 100.0, 0.0),
        Param::float("Yellow saturation", -100.0, 100.0, 0.0),
        Param::float("Yellow luminance", -100.0, 100.0, 0.0),
        Param::float("Green hue", -100.0, 100.0, 0.0),
        Param::float("Green saturation", -100.0, 100.0, 0.0),
        Param::float("Green luminance", -100.0, 100.0, 0.0),
        Param::float("Aqua hue", -100.0, 100.0, 0.0),
        Param::float("Aqua saturation", -100.0, 100.0, 0.0),
        Param::float("Aqua luminance", -100.0, 100.0, 0.0),
        Param::float("Blue hue", -100.0, 100.0, 0.0),
        Param::float("Blue saturation", -100.0, 100.0, 0.0),
        Param::float("Blue luminance", -100.0, 100.0, 0.0),
        Param::float("Purple hue", -100.0, 100.0, 0.0),
        Param::float("Purple saturation", -100.0, 100.0, 0.0),
        Param::float("Purple luminance", -100.0, 100.0, 0.0),
        Param::float("Magenta hue", -100.0, 100.0, 0.0),
        Param::float("Magenta saturation", -100.0, 100.0, 0.0),
        Param::float("Magenta luminance", -100.0, 100.0, 0.0),
    ],
)
.reach(Reach::Fixed(30))
.basic()
.tip("Develop sliders on this layer's pixels. Not Adobe Camera Raw: no raw files, profiles, masks or presets, and the sliders are Photogon's own formulas.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    (kind == FxKind::CameraRaw).then_some(&CAMERA)
}

fn lum(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The sliders that look at one pixel on its own.
fn point(c: [f32; 3], v: &Values) -> [f32; 3] {
    let (warm, tint) = (v[0] / 100.0, v[1] / 100.0);
    let gain = 2f32.powf(v[2]);
    let mut c = [
        c[0] * (1.0 + 0.3 * warm),
        c[1] * (1.0 - 0.15 * tint),
        c[2] * (1.0 - 0.3 * warm),
    ]
    .map(|x| (x * gain).clamp(0.0, 1.0));
    let k = v[3] / 100.0;
    c = c.map(|x| x + (x * x * (3.0 - 2.0 * x) - x) * k);
    let l = lum(c);
    let (shadow, high, white, black) = (
        1.0 - smooth(0.0, 0.6, l),
        smooth(0.4, 1.0, l),
        smooth(0.7, 1.0, l),
        1.0 - smooth(0.0, 0.3, l),
    );
    let (s, h) = (v[5] / 100.0 * shadow * 0.6, v[4] / 100.0 * high * 0.5);
    c = c.map(|x| {
        let x = if s >= 0.0 {
            x + (1.0 - x) * s
        } else {
            x * (1.0 + s)
        };
        let x = if h >= 0.0 {
            x + (1.0 - x) * h
        } else {
            x * (1.0 + h)
        };
        x * (1.0 + v[6] / 100.0 * white * 0.3) + v[7] / 100.0 * black * 0.15
    });
    let grey = lum(c);
    let spread = c.iter().fold(0.0f32, |m, &x| m.max(x)) - c.iter().fold(1.0f32, |m, &x| m.min(x));
    let boost = (1.0 + v[11] / 100.0) * (1.0 + v[10] / 100.0 * (1.0 - spread.clamp(0.0, 1.0)));
    c.map(|x| (grey + (x - grey) * boost).clamp(0.0, 1.0))
}

fn straight(p: [f32; 4]) -> [f32; 3] {
    let a = p[3].max(1e-6);
    [p[0] / a, p[1] / a, p[2] / a]
}

fn blurred(image: &Image, on: bool, sigma: f32) -> Option<Vec<[f32; 4]>> {
    on.then(|| sharpen::gaussian(image, sigma))
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    if kind != FxKind::CameraRaw {
        return None;
    }
    let fine = blurred(image, v[8] != 0.0 || v[12] > 0.0 || v[13] > 0.0, 1.5);
    let wide = blurred(image, v[9] != 0.0 || v[15] != 0.0, 12.0);
    let after = mix::After::new(v);
    let f = ctx.frame;
    let (cx, cy) = (f.x as f32 + f.w as f32 / 2.0, f.y as f32 + f.h as f32 / 2.0);
    let (hw, hh) = ((f.w as f32 / 2.0).max(1.0), (f.h as f32 / 2.0).max(1.0));
    let width = image.width;
    Some(map(image, |x, y| {
        let i = y as usize * width + x as usize;
        let p = image.at(x, y);
        let c0 = straight(p);
        let mut c = point(c0, v);
        let l0 = lum(c0);
        if let Some(near) = &fine {
            let near = straight(near[i]);
            let edge = (l0 - lum(near)).abs();
            let flat = (1.0 - edge * 12.0).clamp(0.0, 1.0);
            let detail = (v[8] / 100.0 * 1.2 + v[12] / 100.0 * 1.5) * (l0 - lum(near));
            c = c.map(|q| q + detail);
            let mix = v[13] / 100.0 * flat;
            c = std::array::from_fn(|k| c[k] + (near[k] - c[k]) * mix);
        }
        if let Some(near) = &wide {
            let mid = 4.0 * l0.clamp(0.0, 1.0) * (1.0 - l0.clamp(0.0, 1.0));
            let around = lum(straight(near[i]));
            let d = v[9] / 100.0 * 1.5 * mid * (l0 - around);
            c = c.map(|q| q + d);
            c = mix::dehaze(c, around, v[15] / 100.0);
        }
        c = after.apply(c);
        let (gx, gy) = (
            image.rect.x as f32 + x as f32,
            image.rect.y as f32 + y as f32,
        );
        let speck = v[20] / 100.0 * mix::grain(gx, gy);
        c = c.map(|q| q + speck);
        let r2 = (((gx - cx) / hw).powi(2) + ((gy - cy) / hh).powi(2)) / 2.0;
        let shade = (1.0 + v[14] / 100.0 * r2.min(1.5)).max(0.0);
        bounded([
            c[0] * shade * p[3],
            c[1] * shade * p[3],
            c[2] * shade * p[3],
            p[3],
        ])
    }))
}
