//! Vibrance and its Saturation, worked out in light. The curves were fitted by
//! the PhotoCraft project to 7,400 colors by Photoshop 25.4 (see `NOTICE.md`);
//! the reference file agrees.

use super::color::Function;
use crate::transfer::{linear_to_srgb, srgb_to_linear};

/// What Saturation takes for the gray of a color: blue has no part in it.
const GRAY: [f32; 2] = [0.288, 0.712];

/// How much a hue, in degrees, is treated as skin, which is changed less.
fn skin(hue: f32) -> f32 {
    match hue {
        h if h <= 30.0 => 1.0,
        h if h < 45.0 => (45.0 - h) / 15.0,
        h if h < 300.0 => 0.0,
        h => (h - 300.0) / 60.0,
    }
}

fn hue([r, g, b]: [f32; 3], max: f32, min: f32) -> f32 {
    let span = max - min;
    let sixth = if max == r {
        ((g - b) / span).rem_euclid(6.0)
    } else if max == g {
        (b - r) / span + 2.0
    } else {
        (r - g) / span + 4.0
    };
    sixth * 60.0
}

/// The hue stays; how far the weakest channel is from the strongest changes,
/// most for middling colors, and the strongest itself a little.
fn vibrant(c: [f32; 3], much: f32) -> [f32; 3] {
    let max = c[0].max(c[1]).max(c[2]);
    let min = c[0].min(c[1]).min(c[2]);
    if max <= 0.0 || max - min <= 1e-9 {
        return c;
    }
    let pure = 1.0 - min / max;
    let pale = 1.0 - pure;
    let dark = (1.0 - max).max(0.0);
    let shape = pure * pale * (2.0 - pure + pure * pure) * max * dark;
    let (new, top) = if much < 0.0 {
        let less = -much;
        let deep = (1.0 - max * 16.0).max(0.0);
        let left = 1.0 - less + less * pure * (1.0 + pure) / 2.0;
        let left = pure * (1.0 - less / 4.0) * left;
        (left * (1.0 + much * deep * deep), max - less * shape)
    } else {
        let usual = 0.14 + dark * (0.17 + much * (1.87 - 1.59 * pure + 0.42 * dark));
        let usual = 0.85 * pure + pale * usual;
        let on_skin = pure * (1.459 * much - 1.826) + dark * (0.626 * much + 0.299 * pure);
        let on_skin = 0.83 * pure + pale * on_skin;
        let more = usual + skin(hue(c, max, min)) * (on_skin - usual);
        let new = pure + much * pure * pale * more.max(0.0);
        (new.min(1.0), max + much / 4.0 * shape)
    };
    let low = top * (1.0 - new);
    c.map(|v| low + (v - min) * (top - low) / (max - min))
}

/// Both from -1 to 1.
pub(super) fn vibrance(amount: f32, saturation: f32) -> Function {
    Box::new(move |p| {
        let mut c = p.map(|v| srgb_to_linear(v.clamp(0.0, 1.0)));
        if amount != 0.0 {
            c = vibrant(c, amount);
        }
        if saturation != 0.0 {
            let gray = GRAY[0] * c[0] + GRAY[1] * c[1];
            c = c.map(|v| (gray + (v - gray) * (1.0 + saturation)).clamp(0.0, 1.0));
        }
        c.map(|v| linear_to_srgb(v.clamp(0.0, 1.0)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dull_colors_gain_more_than_pure_ones_and_gray_stays() {
        let up = vibrance(1.0, 0.0);
        let spread = |c: [f32; 3]| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
        let gain = |c: [f32; 3]| spread(up(c)) - spread(c);
        assert!(gain([0.4, 0.5, 0.6]) > 3.0 * gain([0.02, 0.2, 0.9]));
        let gray = up([0.4; 3]);
        assert!(gray.iter().all(|v| (v - 0.4).abs() < 1e-5));
        // Without Saturation a color has the gray of its red and green.
        let none = vibrance(0.0, -1.0)([0.0, 0.0, 1.0]);
        assert_eq!(none, [0.0; 3]);
    }
}
