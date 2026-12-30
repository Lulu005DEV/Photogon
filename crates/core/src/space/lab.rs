//! Lab pixels: lightness, a and b, each from 0 to 1 as an 8-bit PSD has them:
//! 1 is a lightness of 100, and a and b run from -128 to 127.

use crate::blend::{BlendMode, mix};
use crate::depth::Px;
use crate::mode::lab_of;
use crate::transfer::linear_to_srgb;

/// Where a and b are neutral.
pub const NEUTRAL: f32 = 128.0 / 255.0;

/// Lightness 0 to 100, a and b, as stored.
pub fn stored([l, a, b]: [f32; 3], alpha: f32) -> Px {
    let ab = |v: f32| ((v + 128.0) / 255.0).clamp(0.0, 1.0);
    [(l / 100.0).clamp(0.0, 1.0), ab(a), ab(b), alpha]
}

/// The usual numbers of a stored pixel.
pub fn numbers(p: Px) -> [f32; 3] {
    [p[0] * 100.0, p[1] * 255.0 - 128.0, p[2] * 255.0 - 128.0]
}

/// An sRGB pixel as Lab (D50 white, relative colorimetric).
pub fn from_srgb(p: Px) -> Px {
    stored(lab_of(p), p[3])
}

/// A Lab pixel as sRGB, clipped to what sRGB can show.
pub fn to_srgb(p: Px) -> Px {
    let [r, g, b] = linear(p).map(|v| linear_to_srgb(v.clamp(0.0, 1.0)));
    [r, g, b, p[3]]
}

/// White, as X, Y and Z of a D50 light.
const WHITE: [f32; 3] = [0.9642, 1.0, 0.8249];
/// Where the cube root gives way to a straight line.
const TOE: (f32, f32) = (216.0 / 24_389.0, 24_389.0 / 27.0);

/// X, Y and Z of a stored pixel, white being 1 in each.
pub fn light_of(p: Px) -> [f32; 3] {
    let [l, a, b] = numbers(p);
    let y = (l + 16.0) / 116.0;
    [y + a / 500.0, y, y - b / 200.0].map(|t| {
        if t * t * t > TOE.0 {
            t * t * t
        } else {
            (116.0 * t - 16.0) / TOE.1
        }
    })
}

/// Lightness, a and b of X, Y and Z, white being 1 in each.
pub fn of_light(light: [f32; 3]) -> [f32; 3] {
    let [x, y, z] = light.map(|v| {
        if v > TOE.0 {
            v.cbrt()
        } else {
            (TOE.1 * v + 16.0) / 116.0
        }
    });
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

/// Linear light with sRGB's primaries; beyond 0 to 1 where sRGB ends.
fn linear(p: Px) -> [f32; 3] {
    let light = light_of(p);
    let [x, y, z] = std::array::from_fn(|i| light[i] * WHITE[i]);
    [
        3.133_856 * x - 1.616_867 * y - 0.490_615 * z,
        -0.978_768 * x + 1.916_142 * y + 0.033_454 * z,
        0.071_945 * x - 0.228_991 * y + 1.405_243 * z,
    ]
}

/// Chroma of a stored pixel's a and b, and the direction they point in.
fn polar(c: [f32; 3]) -> (f32, [f32; 2]) {
    let (a, b) = (c[1] - NEUTRAL, c[2] - NEUTRAL);
    let r = a.hypot(b);
    if r <= 1e-6 {
        (0.0, [0.0, 0.0])
    } else {
        (r, [a / r, b / r])
    }
}

fn at(l: f32, chroma: f32, dir: [f32; 2]) -> [f32; 3] {
    let ab = |v: f32| (NEUTRAL + v * chroma).clamp(0.0, 1.0);
    [l, ab(dir[0]), ab(dir[1])]
}

/// Source `s` blended with backdrop `b`, before coverage. Hue, Saturation,
/// Color and Luminosity trade lightness, chroma and direction, which is what
/// Lab is made of. The other modes know only light, not a and b (multiplying
/// two neutral a's would give a green), so they are worked out in sRGB. How
/// Photoshop does those in Lab is not published.
pub fn blend(mode: BlendMode, b: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let ((cb, db), (cs, ds)) = (polar(b), polar(s));
    match mode {
        BlendMode::Hue if cs > 0.0 => at(b[0], cb, ds),
        BlendMode::Hue => at(b[0], 0.0, db),
        BlendMode::Saturation => at(b[0], cs, db),
        BlendMode::Color => [b[0], s[1], s[2]],
        BlendMode::Luminosity => [s[0], b[1], b[2]],
        BlendMode::DarkerColor if s[0] < b[0] => s,
        BlendMode::LighterColor if s[0] > b[0] => s,
        BlendMode::DarkerColor | BlendMode::LighterColor => b,
        other => {
            let rgb = |c: [f32; 3]| to_srgb([c[0], c[1], c[2], 1.0]);
            let (b, s) = (rgb(b), rgb(s));
            let [r, g, b] = mix(other, [b[0], b[1], b[2]], [s[0], s[1], s[2]]);
            let [l, a, b, _] = from_srgb([r, g, b, 1.0]);
            [l, a, b]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_come_back_from_lab() {
        for r in 0..6 {
            for g in 0..6 {
                for b in 0..6 {
                    let c = [r, g, b].map(|v| v as f32 / 5.0);
                    let back = to_srgb(from_srgb([c[0], c[1], c[2], 0.5]));
                    let near = (0..3).all(|i| (back[i] - c[i]).abs() < 0.004);
                    assert!(near && back[3] == 0.5, "{c:?} {back:?}");
                }
            }
        }
        let white = from_srgb([1.0; 4]);
        assert!((white[0] - 1.0).abs() < 1e-3 && (white[1] - NEUTRAL).abs() < 1e-3);
    }

    #[test]
    fn color_and_luminosity_trade_their_parts() {
        let (red, green) = (
            from_srgb([1.0, 0.0, 0.0, 1.0]),
            from_srgb([0.0, 0.6, 0.0, 1.0]),
        );
        let c = |p: Px| [p[0], p[1], p[2]];
        let color = blend(BlendMode::Color, c(red), c(green));
        assert_eq!(color, [red[0], green[1], green[2]]);
        let light = blend(BlendMode::Luminosity, c(red), c(green));
        assert_eq!(light, [green[0], red[1], red[2]]);
        let gray = [0.5, NEUTRAL, NEUTRAL];
        let dim = blend(BlendMode::Multiply, gray, gray);
        assert!(dim[0] < 0.4 && (dim[1] - NEUTRAL).abs() < 1e-3, "{dim:?}");
        let none = blend(BlendMode::Saturation, c(red), gray);
        assert!((none[1] - NEUTRAL).abs() < 1e-6);
    }
}
