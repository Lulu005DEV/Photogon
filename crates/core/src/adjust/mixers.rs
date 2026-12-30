//! Photo Filter, Channel Mixer and Selective Color.

use super::color::{Function, luma};
use crate::blend::set_lum;
use crate::color::{Rgba8, to_f32};
use crate::transfer::{linear_to_srgb, srgb_to_linear};

/// Light of sRGB's red, green and blue as X, Y and Z on a white of D50, and
/// back.
pub(crate) const TO_XYZ: [[f32; 3]; 3] = [
    [0.436_074_7, 0.385_064_9, 0.143_080_4],
    [0.222_504_5, 0.716_878_6, 0.060_616_9],
    [0.013_932_2, 0.097_104_5, 0.714_173_3],
];
pub(crate) const FROM_XYZ: [[f32; 3]; 3] = [
    [3.133_856, -1.616_867, -0.490_615],
    [-0.978_768, 1.916_142, 0.033_454],
    [0.071_945, -0.228_991, 1.405_243],
];

pub(crate) fn times(m: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

/// How much of the light's X, Y and Z a photo filter lets pass.
pub(crate) fn through(colour: Rgba8, density: i32) -> [f32; 3] {
    let c = to_f32(colour);
    let density = (density as f32 / 100.0).clamp(0.0, 1.0);
    let tint = times(&TO_XYZ, [c[0], c[1], c[2]].map(srgb_to_linear));
    let white = times(&TO_XYZ, [1.0; 3]);
    std::array::from_fn(|i| 1.0 + (tint[i] / white[i] - 1.0) * density)
}

/// A coloured filter in front of the lens: X, Y and Z of the light each let
/// through as much as the filter's color has of white, by the density. (That
/// Photoshop works so was found by the PhotoCraft project; see `NOTICE.md`.)
pub(super) fn photo(colour: Rgba8, density: i32, keep_luminosity: bool) -> Function {
    if density <= 0 {
        return Box::new(|p| p);
    }
    let through = through(colour, density);
    Box::new(move |p| {
        let light = times(&TO_XYZ, p.map(srgb_to_linear));
        let light = times(&FROM_XYZ, std::array::from_fn(|i| light[i] * through[i]));
        let out = light.map(|v| linear_to_srgb(v.max(0.0)));
        if keep_luminosity {
            set_lum(out, luma(p))
        } else {
            out
        }
    })
}

pub(super) fn mixer(mono: bool, rows: [[i32; 4]; 4]) -> Function {
    let mix = move |row: [i32; 4], p: [f32; 3]| {
        let sum: f32 = (0..3).map(|i| p[i] * row[i] as f32).sum();
        (sum + row[3] as f32) / 100.0
    };
    Box::new(move |p| {
        if mono {
            [mix(rows[3], p); 3]
        } else {
            std::array::from_fn(|i| mix(rows[i], p))
        }
    })
}

/// How much of a colour family a pixel is, 0 to 1, for the nine families.
/// Its strongest channel and weakest channel each name one; the size of the
/// step from there to the middle channel is how much. (The rule is the one
/// published with FFmpeg's `selectivecolor` filter.)
pub(crate) fn families(p: [f32; 3]) -> [f32; 9] {
    let max = p[0].max(p[1]).max(p[2]);
    let min = p[0].min(p[1]).min(p[2]);
    let middle = p[0] + p[1] + p[2] - max - min;
    let mut w = [0.0; 9];
    for c in 0..3 {
        // Reds, greens and blues: this channel is the strongest.
        if p[c] >= max {
            w[2 * c] = max - middle;
        }
        // Cyans, magentas and yellows: it is the weakest.
        if p[c] <= min {
            w[(2 * c + 3) % 6] = middle - min;
        }
    }
    if min > 0.5 {
        w[6] = (min - 0.5) * 2.0;
    }
    if max > 0.0 && min < 1.0 {
        w[7] = 1.0 - (max - 0.5).abs() - (min - 0.5).abs();
    }
    if max < 0.5 {
        w[8] = (0.5 - max) * 2.0;
    }
    w
}

pub(super) fn selective(relative: bool, shifts: [[i32; 4]; 9]) -> Function {
    let shifts = shifts.map(|s| s.map(|v| v as f32 / 100.0));
    Box::new(move |p| {
        let p = p.map(|v| v.clamp(0.0, 1.0));
        let weight = families(p);
        std::array::from_fn(|c| {
            let v = p[c];
            let mut out = v;
            for (w, shift) in weight.iter().zip(&shifts) {
                // Black goes in with every ink, less where the ink itself is.
                let (ink, black) = (shift[c], shift[3]);
                let mut change = (-1.0 - ink) * black - ink;
                if relative {
                    change *= 1.0 - v;
                }
                out += change.clamp(-v, 1.0 - v) * w;
            }
            out.clamp(0.0, 1.0)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_density_filter_multiplies_and_zero_density_does_nothing() {
        let orange = [236, 138, 0, 255];
        let strong = photo(orange, 100, false)([1.0, 1.0, 1.0]);
        assert!(strong[0] > strong[1] && strong[1] > strong[2] && strong[2] < 1e-3);
        assert_eq!(photo(orange, 0, false)([0.2, 0.4, 0.6]), [0.2, 0.4, 0.6]);
        let kept = photo(orange, 100, true)([0.5, 0.5, 0.5]);
        assert!((luma(kept) - 0.5).abs() < 0.01);
    }

    #[test]
    fn the_mixer_can_swap_channels_and_make_grey() {
        let swap = mixer(
            false,
            [[0, 0, 100, 0], [0, 100, 0, 0], [100, 0, 0, 0], [0; 4]],
        );
        assert_eq!(swap([0.1, 0.2, 0.3]), [0.3, 0.2, 0.1]);
        let grey = mixer(
            true,
            [
                [100, 0, 0, 0],
                [0, 100, 0, 0],
                [0, 0, 100, 0],
                [50, 50, 0, 0],
            ],
        );
        assert_eq!(grey([0.2, 0.4, 0.9]), [0.3; 3]);
    }

    #[test]
    fn selective_color_moves_only_the_chosen_family() {
        let mut shifts = [[0; 4]; 9];
        shifts[0][0] = -100; // reds: less cyan, so redder
        let f = selective(false, shifts);
        let red = f([0.8, 0.2, 0.2]);
        assert!(red[0] > 0.9, "{red:?}");
        let blue = f([0.2, 0.2, 0.8]);
        assert!(
            (blue[0] - 0.2).abs() < 0.02 && (blue[2] - 0.8).abs() < 0.02,
            "{blue:?}"
        );
    }
}
