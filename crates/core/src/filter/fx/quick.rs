//! The filters that run at once: Average, Blur, Blur More, Sharpen Edges and
//! Sharpen More. And HSB/HSL, which swaps channels.

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::luma;
use super::{Ctx, Values};
use crate::color::{hsl_to_rgb, rgb_to_hsl};
use crate::filter::{Image, sharpen};

static AVERAGE: Spec = Spec::new("Average", Group::Blur, &[])
    .tip("Fills with the average color of the layer or the selection.");
static BLUR: Spec = Spec::new("Blur", Group::Blur, &[])
    .reach(Reach::Fixed(3))
    .spreads()
    .tip("Softens a little, without settings.");
static BLUR_MORE: Spec = Spec::new("Blur More", Group::Blur, &[])
    .reach(Reach::Fixed(6))
    .spreads()
    .tip("Softens three times as much as Blur.");
static SHARPEN_EDGES: Spec = Spec::new("Sharpen Edges", Group::Sharpen, &[])
    .reach(Reach::Fixed(4))
    .tip("Sharpens where the picture changes a lot and leaves smooth areas alone.");
static SHARPEN_MORE: Spec = Spec::new("Sharpen More", Group::Sharpen, &[])
    .reach(Reach::Fixed(4))
    .tip("Three times as strong as Sharpen.");

const MODES: &[&str] = &["RGB", "HSB", "HSL"];
static HSB_HSL: Spec = Spec::new(
    "HSB/HSL",
    Group::Other,
    &[
        Param::choice("Color Input Mode", MODES, 0),
        Param::choice("Row Order", MODES, 1),
    ],
)
.tip("Reads the three channels as one set of values and writes them as another, for work on hue, saturation or brightness alone.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::Average => Some(&AVERAGE),
        FxKind::Blur => Some(&BLUR),
        FxKind::BlurMore => Some(&BLUR_MORE),
        FxKind::SharpenEdges => Some(&SHARPEN_EDGES),
        FxKind::SharpenMore => Some(&SHARPEN_MORE),
        FxKind::HsbHsl => Some(&HSB_HSL),
        _ => None,
    }
}

/// How strongly Sharpen works, and what More makes of it.
const SHARPEN: f32 = 0.5;

/// The mean color of the pixels, each counted by its opacity and `weight`.
pub(in crate::filter) fn mean(px: &[[f32; 4]], weight: impl Fn(usize) -> f32) -> [f32; 3] {
    let mut sum = [0.0f64; 4];
    for (i, p) in px.iter().enumerate() {
        let w = f64::from(weight(i));
        sum.iter_mut()
            .zip(p)
            .for_each(|(s, v)| *s += f64::from(*v) * w);
    }
    let all = sum[3].max(1e-9);
    [0, 1, 2].map(|c| (sum[c] / all) as f32)
}

fn average(image: &Image, ctx: &Ctx) -> Vec<[f32; 4]> {
    let (r, f) = (image.rect, ctx.frame);
    let inside = |i: usize| {
        let (x, y) = (
            r.x + (i % image.width) as i32,
            r.y + (i / image.width) as i32,
        );
        f32::from(u8::from(f.contains(x, y)))
    };
    let [red, green, blue] = mean(&image.data, inside);
    let fill = |p: &[f32; 4]| [red * p[3], green * p[3], blue * p[3], p[3]];
    image.data.iter().map(fill).collect()
}

/// Sharpening that fades out where the brightness hardly changes.
fn edges(image: &Image) -> Vec<[f32; 4]> {
    let sharp = sharpen::unsharp(image, 0.8, SHARPEN * 3.0, 0);
    let light = |x: isize, y: isize| luma(image.at(x, y));
    sharp
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            let (x, y) = ((i % image.width) as isize, (i / image.width) as isize);
            let across = light(x + 1, y) - light(x - 1, y);
            let down = light(x, y + 1) - light(x, y - 1);
            let t = ((across.hypot(down) - 0.06) / 0.14).clamp(0.0, 1.0);
            let p = image.data[i];
            std::array::from_fn(|c| p[c] + (s[c] - p[c]) * t)
        })
        .collect()
}

fn rgb_to_hsb(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let (h, _, _) = rgb_to_hsl(r, g, b);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let s = if max > 0.0 { (max - min) / max } else { 0.0 };
    (h, s, max)
}

fn hsb_to_rgb(h: f32, s: f32, b: f32) -> (f32, f32, f32) {
    let l = b * (1.0 - s / 2.0);
    let room = l.min(1.0 - l);
    let s = if room > 0.0 { (b - l) / room } else { 0.0 };
    hsl_to_rgb(h, s, l)
}

/// Colors as three numbers from 0 to 1 in the chosen set.
fn convert(image: &Image, from: usize, to: usize) -> Vec<[f32; 4]> {
    let pixel = |p: &[f32; 4]| {
        if p[3] <= 0.0 {
            return *p;
        }
        let v = [0, 1, 2].map(|c| (p[c] / p[3]).clamp(0.0, 1.0));
        let (r, g, b) = match from {
            1 => hsb_to_rgb(v[0], v[1], v[2]),
            2 => hsl_to_rgb(v[0], v[1], v[2]),
            _ => (v[0], v[1], v[2]),
        };
        let (a, b, c) = match to {
            1 => rgb_to_hsb(r, g, b),
            2 => rgb_to_hsl(r, g, b),
            _ => (r, g, b),
        };
        [a, b, c, 1.0].map(|v| v.clamp(0.0, 1.0) * p[3])
    };
    image.data.iter().map(pixel).collect()
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    Some(match kind {
        FxKind::Average => average(image, ctx),
        FxKind::Blur => sharpen::gaussian(image, 0.6),
        FxKind::BlurMore => sharpen::gaussian(image, 1.8),
        FxKind::SharpenEdges => edges(image),
        FxKind::SharpenMore => sharpen::unsharp(image, 0.8, SHARPEN * 3.0, 0),
        FxKind::HsbHsl => convert(image, v[0] as usize, v[1] as usize),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsb_goes_there_and_back() {
        for c in [
            (0.9, 0.2, 0.1),
            (0.3, 0.7, 0.5),
            (0.5, 0.5, 0.5),
            (0.0, 0.0, 0.0),
        ] {
            let (h, s, b) = rgb_to_hsb(c.0, c.1, c.2);
            let back = hsb_to_rgb(h, s, b);
            let off = (back.0 - c.0).abs() + (back.1 - c.1).abs() + (back.2 - c.2).abs();
            assert!(off < 1e-4, "{c:?} {back:?}");
        }
    }
}
