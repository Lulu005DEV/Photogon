//! Adjustments of Lab pictures, on lightness, a and b themselves where a file
//! made in Photoshop shows that it does so. The others are worked out in sRGB.
//!
//! Hue turns round a square: a and b have a largest value, not a length, and
//! both the hue and the saturation go by it. Colorize puts one a and b on all
//! pixels, and Photo Filter colors the light but leaves lightness as it was.
//! (That Hue/Saturation goes round a square was first noted by the PhotoCraft
//! project; see NOTICE.md.)

use super::adjust::{Rule, mapped, pick, tables};
use super::lab::{NEUTRAL, from_srgb, light_of, numbers, of_light, stored, to_srgb};
use super::{Lab, Own};
use crate::adjust::Adjustment;
use crate::adjust::hue_sat::{Ranges, gain, lightened};
use crate::adjust::lut::lookup;
use crate::adjust::mixers::through;
use crate::color::rgb_to_hsl;
use crate::depth::Px;

pub fn lab(a: &Adjustment, own: &Own) -> Rule<Px> {
    if let Some(t) = tables(a, own) {
        return Box::new(move |[l, a, b, alpha]| {
            let l = lookup(&t[0], lookup(&t[1], l));
            [l, lookup(&t[2], a), lookup(&t[3], b), alpha]
        });
    }
    if let Some(table) = mapped::<Lab>(own, a) {
        return Box::new(move |p| with(pick(&table, p[0]), p[3]));
    }
    match a {
        Adjustment::BrightnessContrast { .. } => {
            let on_light = a.mapper_in(own);
            Box::new(move |p| {
                let l = on_light.map([p[0], p[0], p[0], 1.0])[0];
                [l, p[1], p[2], p[3]]
            })
        }
        Adjustment::Invert => {
            // Whole numbers turn round, which moves neutral by one; finer
            // ones turn round neutral itself.
            let ends = if own.eight { 1.0 } else { 2.0 * NEUTRAL };
            let turned = move |v: f32| (ends - v).clamp(0.0, 1.0);
            Box::new(move |[l, a, b, alpha]| [1.0 - l, turned(a), turned(b), alpha])
        }
        Adjustment::Posterize { .. } => {
            let each = a.mapper_in(own);
            Box::new(move |p| each.map(p))
        }
        Adjustment::Desaturate => Box::new(|p| [p[0], NEUTRAL, NEUTRAL, p[3]]),
        Adjustment::Threshold { .. } | Adjustment::Equalize { .. } => {
            let gray = a.mapper();
            let threshold = matches!(a, Adjustment::Threshold { .. });
            Box::new(move |p| {
                let l = gray.map([p[0], p[0], p[0], 1.0])[0];
                match threshold {
                    true => [l, NEUTRAL, NEUTRAL, p[3]],
                    false => [l, p[1], p[2], p[3]],
                }
            })
        }
        Adjustment::HueSaturation {
            hue,
            saturation,
            lightness,
            colorize: true,
            ..
        } => colorized([*hue, *saturation, *lightness]),
        Adjustment::HueSaturation {
            hue,
            saturation,
            lightness,
            ranges,
            limits,
            ..
        } => {
            let ranges = Ranges::new(ranges.as_deref(), limits.as_deref());
            turned([*hue, *saturation, *lightness], ranges)
        }
        Adjustment::PhotoFilter {
            colour,
            density,
            keep_luminosity,
        } => filtered(through(*colour, *density), *keep_luminosity),
        _ => {
            let in_rgb = a.mapper();
            Box::new(move |p| from_srgb(in_rgb.map(to_srgb(p))))
        }
    }
}

fn with(mut p: Px, alpha: f32) -> Px {
    p[3] = alpha;
    p
}

/// Where on the square round neutral a and b are, in turns, and how large the
/// square is.
fn on_square(a: f32, b: f32) -> (f32, f32) {
    let size = a.abs().max(b.abs());
    if size <= 0.0 {
        return (0.0, 0.0);
    }
    let eighths = if a >= size && b > -size {
        b / size
    } else if b >= size {
        2.0 - a / size
    } else if a <= -size {
        4.0 - b / size
    } else {
        6.0 + a / size
    };
    (eighths / 8.0, size)
}

/// The a and b there.
fn from_square(turns: f32, size: f32) -> [f32; 2] {
    let at = (turns.rem_euclid(1.0) * 8.0 + 1.0).rem_euclid(8.0) - 1.0;
    if at < 1.0 {
        [size, at * size]
    } else if at < 3.0 {
        [(2.0 - at) * size, size]
    } else if at < 5.0 {
        [-size, (4.0 - at) * size]
    } else {
        [(at - 6.0) * size, -size]
    }
}

/// Hue/Saturation. The color ranges go by the hue a pixel has in sRGB.
fn turned([hue, saturation, lightness]: [i32; 3], ranges: Ranges) -> Rule<Px> {
    let (hue, saturation) = (hue as f32, saturation as f32 / 100.0);
    let lightness = (lightness as f32 / 100.0).clamp(-1.0, 1.0);
    Box::new(move |p| {
        let [_, a, b] = numbers(p);
        let (at, size) = on_square(a, b);
        let mut l = lightened(p[0], lightness);
        let (mut turn, mut boost) = (hue, 1.0);
        if ranges.any() && size > 0.0 {
            let [r, g, b, _] = to_srgb(p);
            let own = ranges.at(rgb_to_hsl(r, g, b).0 * 360.0);
            (turn, boost) = (turn + own.hue, own.gain);
            l = lightened(l, own.lightness);
        }
        let size = (size * gain(saturation) * boost).clamp(0.0, 128.0);
        let [a, b] = from_square(at + turn / 360.0, size);
        stored([l * 100.0, a, b], p[3])
    })
}

/// Colorize. Its hue 0 is red, which in Lab points 40 degrees round from a.
fn colorized([hue, saturation, lightness]: [i32; 3]) -> Rule<Px> {
    let (sin, cos) = (hue as f32 + 40.0).to_radians().sin_cos();
    let size = (50.0 + saturation as f32 / 2.0).clamp(0.0, 100.0) / sin.abs().max(cos.abs());
    let lightness = (lightness as f32 / 100.0).clamp(-1.0, 1.0);
    let [a, b] = [cos, sin].map(|v| (v * size).round());
    Box::new(move |p| stored([lightened(p[0], lightness) * 100.0, a, b], p[3]))
}

/// Photo Filter: `through` is how much of X, Y and Z the filter lets pass.
fn filtered(through: [f32; 3], keep: bool) -> Rule<Px> {
    Box::new(move |p| {
        let light = light_of(p);
        let [l, a, b] = of_light(std::array::from_fn(|i| light[i] * through[i]));
        stored([if keep { p[0] * 100.0 } else { l }, a, b], p[3])
    })
}
