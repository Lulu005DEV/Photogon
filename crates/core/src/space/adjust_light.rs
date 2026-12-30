//! Adjustments of 32-bit pictures. Photoshop does most of them on the amounts
//! of light as they are stored, not on the numbers people know from other
//! pictures, and clips neither end: that is what files made there show.

use super::adjust::Rule;
use super::linear::with_lum;
use crate::adjust::hue_sat::{Ranges, lightened, toned};
use crate::adjust::lut::{self, STEPS, Table, lookup};
use crate::adjust::mixers::{through, times};
use crate::adjust::{Adjustment, LevelsChannel, legacy_line};
use crate::color::{hsl_to_rgb, to_f32};
use crate::depth::Px;
use crate::transfer::{decode_pixel, encode_pixel};

/// sRGB's light as X, Y and Z under its own white, which Photo Filter goes
/// through here, and the way back.
const TO_DAYLIGHT: [[f32; 3]; 3] = [
    [0.412_390_8, 0.357_584_33, 0.180_480_8],
    [0.212_639, 0.715_168_65, 0.072_192_32],
    [0.019_330_82, 0.119_194_78, 0.950_532_14],
];
const FROM_DAYLIGHT: [[f32; 3]; 3] = [
    [3.240_97, -1.537_383_2, -0.498_610_76],
    [-0.969_243_65, 1.875_967_5, 0.041_555_06],
    [0.055_630_08, -0.203_976_96, 1.056_971_5],
];

/// `f` for red, green and blue, coverage kept.
fn each(f: impl Fn(usize, f32) -> f32 + Send + Sync + 'static) -> Rule<Px> {
    Box::new(move |p| [f(0, p[0]), f(1, p[1]), f(2, p[2]), p[3]])
}

fn together(f: impl Fn([f32; 3]) -> [f32; 3] + Send + Sync + 'static) -> Rule<Px> {
    Box::new(move |p| {
        let [r, g, b] = f([p[0], p[1], p[2]]);
        [r, g, b, p[3]]
    })
}

/// A power of what may be below black, where it turns round.
fn power(v: f32, by: f32) -> f32 {
    if by == 1.0 {
        v
    } else {
        v.abs().powf(by).copysign(v)
    }
}

/// Levels, going on beyond black and white.
fn level(c: &LevelsChannel, v: f32) -> f32 {
    if *c == LevelsChannel::default() {
        return v;
    }
    let [black, white, low, high] =
        [c.black, c.white, c.out_black, c.out_white].map(|v| f32::from(v) / 255.0);
    let t = (v - black) / (white - black).max(1.0 / 255.0);
    low + power(t, 1.0 / c.gamma) * (high - low)
}

/// A curve, going on straight beyond black and white.
fn along(t: &Table, v: f32) -> f32 {
    let last = STEPS;
    if v < 0.0 {
        t[0] + (t[1] - t[0]) * v * last as f32
    } else if v > 1.0 {
        t[last] + (t[last] - t[last - 1]) * (v - 1.0) * last as f32
    } else {
        lookup(t, v)
    }
}

/// What is within black and white by `f`, what is outside left alone.
fn within(f: impl Fn([f32; 3]) -> [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let inside = c.map(|v| v.clamp(0.0, 1.0));
    let to = f(inside);
    std::array::from_fn(|i| if c[i] == inside[i] { to[i] } else { c[i] })
}

/// Percent of a channel, in the steps the mixer has for it.
fn share(percent: i32) -> f32 {
    (percent as f32 * 10.24).trunc() / 1024.0
}

pub fn rule(a: &Adjustment) -> Rule<Px> {
    match a {
        Adjustment::Exposure {
            stops,
            offset,
            gamma,
        } => {
            let (gain, offset, by) = (stops.exp2(), *offset, 1.0 / gamma.clamp(0.1, 10.0));
            each(move |_, v| power(v * gain + offset, by))
        }
        Adjustment::Levels(set) => {
            let set = *set;
            each(move |i, v| level(&set[0], level(&set[i + 1], v)))
        }
        Adjustment::Curves(_) => match lut::apart(a, false).map(Box::new) {
            Some(t) => each(move |i, v| along(&t[0], along(&t[i + 1], v))),
            None => each(|_, v| v),
        },
        Adjustment::BrightnessContrast {
            brightness,
            contrast,
            legacy: true,
        } => {
            let line = legacy_line(*brightness, *contrast);
            each(move |_, v| line(v))
        }
        Adjustment::ChannelMixer { mono, rows, .. } => {
            let (mono, rows) = (*mono, *rows);
            let mix = move |row: [i32; 4], c: [f32; 3]| {
                let sum: f32 = (0..3).map(|i| c[i] * share(row[i])).sum();
                sum + row[3] as f32 / 100.0 * 255.0 / 512.0
            };
            together(move |c| match mono {
                true => [mix(rows[3], c); 3],
                false => [0, 1, 2].map(|i| mix(rows[i], c)),
            })
        }
        Adjustment::HueSaturation {
            hue,
            saturation,
            lightness,
            colorize,
            ranges,
            limits,
        } => {
            let ranges = Ranges::new(ranges.as_deref(), limits.as_deref());
            let unit = |v: i32| (v as f32 / 100.0).clamp(-1.0, 1.0);
            let [h, s, l] = [*hue as f32, unit(*saturation), unit(*lightness)];
            match colorize {
                true => colorized(h, (0.5 + s / 2.0) * (1.0 - l.abs()), l),
                false => together(move |c| toned(c, [h, s, l], &ranges)),
            }
        }
        Adjustment::PhotoFilter {
            colour,
            density,
            keep_luminosity,
        } => {
            // Keeping the luminosity is keeping Y.
            let pass = through(*colour, *density);
            let y = if *keep_luminosity {
                pass[1].max(1e-6)
            } else {
                1.0
            };
            let pass = pass.map(|v| v / y);
            together(move |c| {
                let light = times(&TO_DAYLIGHT, c);
                times(&FROM_DAYLIGHT, [0, 1, 2].map(|i| light[i] * pass[i]))
            })
        }
        Adjustment::BlackWhite {
            weights,
            others,
            tint,
        } => {
            let plain = Adjustment::BlackWhite {
                weights: *weights,
                others: *others,
                tint: None,
            };
            let gray = plain.mapper();
            let tint = tint.map(to_f32);
            Box::new(move |p| {
                let v = gray.map(p)[0].max(0.0);
                let [r, g, b] = tint.map_or([v; 3], |t| with_lum([t[0], t[1], t[2]], v));
                [r, g, b, p[3]]
            })
        }
        Adjustment::BrightnessContrast { .. } | Adjustment::ColorBalance { .. } => {
            let map = a.mapper();
            let inside = move |c: [f32; 3]| {
                let [r, g, b, _] = map.map([c[0], c[1], c[2], 1.0]);
                [r, g, b]
            };
            together(move |c| within(&inside, c))
        }
        _ => as_seen(a),
    }
}

/// Colorize: one hue and strength for all, as bright as the pixel was.
fn colorized(hue: f32, saturation: f32, lightness: f32) -> Rule<Px> {
    let hue = (hue / 360.0).rem_euclid(1.0);
    together(move |[r, g, b]| {
        let l = (r.max(g).max(b) + r.min(g).min(b)) / 2.0;
        // Above white there is no room for color, but there is light.
        let over = l.max(1.0);
        let l = lightened(l / over, lightness);
        let (r, g, b) = hsl_to_rgb(hue, saturation.clamp(0.0, 1.0), l.max(0.0));
        [r * over, g * over, b * over]
    })
}

/// The others know numbers up to white, as people know them. A brighter pixel
/// is dimmed until it fits, changed, and made as bright again.
fn as_seen(a: &Adjustment) -> Rule<Px> {
    let map = a.mapper();
    Box::new(move |p| {
        let q = encode_pixel(p);
        let over = q[0].max(q[1]).max(q[2]).max(1.0);
        let fits = [q[0] / over, q[1] / over, q[2] / over, q[3]];
        let [r, g, b, alpha] = map.map(fits);
        decode_pixel([r * over, g * over, b * over, alpha])
    })
}

#[cfg(test)]
#[path = "adjust_light_tests.rs"]
mod tests;
