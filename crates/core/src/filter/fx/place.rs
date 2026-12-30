//! Offset (slide the picture) and Custom (a 5 by 5 matrix).

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{bounded, map};
use super::{Ctx, Values};
use crate::filter::Image;

const UNDEFINED: &[&str] = &["Set to transparent", "Repeat edge pixels", "Wrap around"];

static OFFSET: Spec = Spec::new(
    "Offset",
    Group::Other,
    &[
        Param::float("Horizontal (px)", -4000.0, 4000.0, 0.0),
        Param::float("Vertical (px)", -4000.0, 4000.0, 0.0),
        Param::choice("Undefined areas", UNDEFINED, 2),
    ],
)
.reach(Reach::Whole)
.spreads()
.tip("Slides the picture inside the selection, or inside the canvas.");

const fn matrix() -> [Param; 27] {
    let mut list = [Param::cell("Matrix", -999, 999, 0); 27];
    list[12] = Param::cell("Matrix", -999, 999, 1);
    list[25] = Param::float("Scale", 1.0, 9999.0, 1.0);
    list[26] = Param::float("Offset (levels)", -255.0, 255.0, 0.0);
    list
}

static CUSTOM_PARAMS: [Param; 27] = matrix();

static CUSTOM: Spec = Spec::new("Custom", Group::Other, &CUSTOM_PARAMS)
    .reach(Reach::Fixed(2))
    .tip("A 5 by 5 matrix of weights, divided by Scale, plus Offset. It changes color and leaves transparency alone.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::Offset => Some(&OFFSET),
        FxKind::Custom => Some(&CUSTOM),
        _ => None,
    }
}

fn offset(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let f = ctx.frame;
    let (dx, dy) = (v[0].round() as i32, v[1].round() as i32);
    let mode = v[2] as usize;
    map(image, |lx, ly| {
        let (x, y) = (image.rect.x + lx as i32, image.rect.y + ly as i32);
        let here = image.data[ly as usize * image.width + lx as usize];
        if x < f.x || y < f.y || x >= f.right() || y >= f.bottom() {
            return here;
        }
        let (mut sx, mut sy) = (x - dx, y - dy);
        let outside = sx < f.x || sy < f.y || sx >= f.right() || sy >= f.bottom();
        match mode {
            0 if outside => return [0.0; 4],
            2 => {
                sx = f.x + (sx - f.x).rem_euclid(f.w);
                sy = f.y + (sy - f.y).rem_euclid(f.h);
            }
            _ => {
                sx = sx.clamp(f.x, f.right() - 1);
                sy = sy.clamp(f.y, f.bottom() - 1);
            }
        }
        image.at((sx - image.rect.x) as isize, (sy - image.rect.y) as isize)
    })
}

fn custom(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let scale = v[25].max(1.0);
    let shift = v[26] / 255.0;
    map(image, |x, y| {
        let mut sum = [0.0f32; 3];
        for j in 0..5 {
            for i in 0..5 {
                let k = v[j * 5 + i];
                if k != 0.0 {
                    let p = image.at(x + i as isize - 2, y + j as isize - 2);
                    sum.iter_mut().zip(p).for_each(|(s, c)| *s += k * c);
                }
            }
        }
        let a = image.data[y as usize * image.width + x as usize][3];
        let c = |i: usize| (sum[i] / scale + shift * a).clamp(0.0, a);
        bounded([c(0), c(1), c(2), a])
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::Offset => Some(offset(image, ctx, v)),
        FxKind::Custom => Some(custom(image, v)),
        _ => None,
    }
}
