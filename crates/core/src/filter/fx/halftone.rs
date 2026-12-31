//! Colour Halftone: the picture as screens of round dots, one per ink.

use rayon::prelude::*;

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{bilinear, bounded};
use super::{Ctx, Values};
use crate::filter::Image;

static HALFTONE: Spec = Spec::new(
    "Color Halftone",
    Group::Pixelate,
    &[
        Param::float("Max radius (px)", 4.0, 127.0, 8.0),
        Param::choice("Style", &["Print (dots on white)", "Screen (dots on black)"], 0),
        Param::angle("Angle 1 (cyan or red)", 108.0),
        Param::angle("Angle 2 (magenta or green)", 162.0),
        Param::angle("Angle 3 (yellow or blue)", 90.0),
        Param::angle("Angle 4 (black)", 45.0),
    ],
)
.reach(Reach::Setting(0, 2.0))
.tip("Print makes cyan, magenta, yellow and black dots, as on paper. Screen makes red, green and blue dots on black.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    (kind == FxKind::ColourHalftone).then_some(&HALFTONE)
}

/// Cyan, magenta, yellow and black amounts. Black only takes over the darkest
/// part of the colour, and the other inks are cut back so that laying them
/// over each other gives the original colour again: (1-c')(1-k) = 1-c.
fn inks(rgb: [f32; 3]) -> [f32; 4] {
    let [c, m, y] = rgb.map(|v| 1.0 - v.clamp(0.0, 1.0));
    let k = ((c.min(m).min(y) - 0.5) * 2.0).max(0.0);
    let cut = |v: f32| ((v - k) / (1.0 - k).max(1e-4)).clamp(0.0, 1.0);
    [cut(c), cut(m), cut(y), k]
}

/// The radius of a dot that covers so much of its cell, whose side is 1. Up to
/// a half the dot is round; larger ones run into their neighbors, and what
/// lies beyond the cell's sides is not counted twice.
fn reach_of(share: f32) -> f32 {
    let covers = |r: f32| {
        let disc = std::f32::consts::PI * r * r;
        if r <= 0.5 {
            return disc;
        }
        let beyond = r * r * (0.5 / r).acos() - 0.5 * (r * r - 0.25).sqrt();
        disc - 4.0 * beyond
    };
    if share <= std::f32::consts::FRAC_PI_4 {
        return (share / std::f32::consts::PI).sqrt();
    }
    let (mut low, mut high) = (0.5, std::f32::consts::FRAC_1_SQRT_2);
    for _ in 0..12 {
        let mid = (low + high) / 2.0;
        if covers(mid) < share {
            low = mid;
        } else {
            high = mid;
        }
    }
    if share >= 1.0 {
        std::f32::consts::FRAC_1_SQRT_2
    } else {
        (low + high) / 2.0
    }
}

/// One screen: how large the dot in each cell of a grid turned by `angle` is,
/// as a part of the cell.
struct Screen {
    sizes: Vec<f32>,
    first: (i32, i32),
    width: usize,
    cell: f32,
    sin_cos: (f32, f32),
}

impl Screen {
    fn new(
        image: &Image,
        level: &(impl Fn([f32; 4]) -> f32 + Sync),
        angle: f32,
        cell: f32,
    ) -> Self {
        let (sin, cos) = angle.to_radians().sin_cos();
        let (ox, oy) = (image.rect.x as f32, image.rect.y as f32);
        let (w, h) = (
            image.width as f32,
            (image.data.len() / image.width.max(1)) as f32,
        );
        let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(|(x, y)| {
            let (x, y) = (x + ox, y + oy);
            (x * cos + y * sin, -x * sin + y * cos)
        });
        let range = |f: fn(&(f32, f32)) -> f32| {
            let lo = corners.iter().map(f).fold(f32::MAX, f32::min);
            let hi = corners.iter().map(f).fold(f32::MIN, f32::max);
            (
                (lo / cell).floor() as i32 - 1,
                (hi / cell).ceil() as i32 + 1,
            )
        };
        let ((i0, i1), (j0, j1)) = (range(|c| c.0), range(|c| c.1));
        let width = (i1 - i0 + 1) as usize;
        let d = cell * 0.25;
        let sizes = (0..(j1 - j0 + 1) as usize * width)
            .into_par_iter()
            .map(|n| {
                let (i, j) = (i0 + (n % width) as i32, j0 + (n / width) as i32);
                let (u, v) = ((i as f32 + 0.5) * cell, (j as f32 + 0.5) * cell);
                let (mut sum, mut seen) = (0.0f32, 0.0f32);
                for (a, b) in [(0.0, 0.0), (d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d)] {
                    let (u, v) = (u + a, v + b);
                    let (x, y) = (u * cos - v * sin, u * sin + v * cos);
                    // Clear places have no color to go by.
                    let p = bilinear(image, x - ox, y - oy);
                    sum += level(p) * p[3];
                    seen += p[3];
                }
                reach_of((sum / seen.max(1e-6)).clamp(0.0, 1.0))
            })
            .collect();
        Self {
            sizes,
            first: (i0, j0),
            width,
            cell,
            sin_cos: (sin, cos),
        }
    }

    /// How much of the pixel at (`x`, `y`) a dot covers, from 0 to 1.
    fn cover(&self, x: f32, y: f32) -> f32 {
        let (sin, cos) = self.sin_cos;
        let (u, v) = (x * cos + y * sin, -x * sin + y * cos);
        let (ci, cj) = (
            (u / self.cell).floor() as i32,
            (v / self.cell).floor() as i32,
        );
        let mut cover: f32 = 0.0;
        for j in cj - 1..=cj + 1 {
            for i in ci - 1..=ci + 1 {
                let at = (j - self.first.1) as usize * self.width + (i - self.first.0) as usize;
                let r = self.cell * self.sizes.get(at).copied().unwrap_or(0.0);
                let dist =
                    (u - (i as f32 + 0.5) * self.cell).hypot(v - (j as f32 + 0.5) * self.cell);
                // Dots smaller than a pixel fade out instead of leaving specks.
                let edge = (r - dist + 0.5).clamp(0.0, 1.0) * (r * 2.0).min(1.0);
                cover = cover.max(edge);
            }
        }
        cover
    }
}

fn halftone(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let cell = v[0] * std::f32::consts::SQRT_2;
    let print = v[1] < 0.5;
    let screens: Vec<Screen> = (0..if print { 4 } else { 3 })
        .map(|c| {
            let level = move |p: [f32; 4]| {
                let a = p[3].max(1e-6);
                let rgb = [p[0] / a, p[1] / a, p[2] / a];
                if print { inks(rgb)[c] } else { rgb[c] }
            };
            Screen::new(image, &level, v[2 + c], cell)
        })
        .collect();
    let (ox, oy) = (image.rect.x as f32, image.rect.y as f32);
    (0..image.data.len())
        .into_par_iter()
        .map(|n| {
            let (x, y) = (ox + (n % image.width) as f32, oy + (n / image.width) as f32);
            let cover: Vec<f32> = screens.iter().map(|s| s.cover(x, y)).collect();
            let a = image.data[n][3];
            let rgb: [f32; 3] = if print {
                let k = 1.0 - cover[3];
                std::array::from_fn(|c| (1.0 - cover[c]) * k)
            } else {
                std::array::from_fn(|c| cover[c])
            };
            bounded([rgb[0] * a, rgb[1] * a, rgb[2] * a, a])
        })
        .collect()
}

pub(super) fn run(kind: FxKind, image: &Image, _ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    (kind == FxKind::ColourHalftone).then(|| halftone(image, v))
}
