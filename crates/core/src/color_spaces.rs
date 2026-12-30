//! Colour in the spaces the pickers show: HSB (hue, saturation, brightness)
//! and CIE L*a*b* with a D50 white, as Photoshop shows it.

use crate::color::Rgba8;
use crate::transfer::linear_to_srgb;

/// Hue in degrees (0 to 360), saturation and brightness as 0 to 100.
pub fn rgb_to_hsb(c: Rgba8) -> [f32; 3] {
    let [r, g, b] = [0, 1, 2].map(|i| f32::from(c[i]) / 255.0);
    let top = r.max(g).max(b);
    let span = top - r.min(g).min(b);
    let hue = if span <= 0.0 {
        0.0
    } else if top == r {
        ((g - b) / span).rem_euclid(6.0) * 60.0
    } else if top == g {
        ((b - r) / span + 2.0) * 60.0
    } else {
        ((r - g) / span + 4.0) * 60.0
    };
    let saturation = if top <= 0.0 { 0.0 } else { span / top };
    [hue, saturation * 100.0, top * 100.0]
}

/// The inverse of `rgb_to_hsb`; the result is opaque.
pub fn hsb_to_rgb([h, s, b]: [f32; 3]) -> Rgba8 {
    let (s, b) = ((s / 100.0).clamp(0.0, 1.0), (b / 100.0).clamp(0.0, 1.0));
    let sector = h.rem_euclid(360.0) / 60.0;
    let chroma = b * s;
    let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r, g, bl) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = b - chroma;
    let [r, g, bl] = [r + m, g + m, bl + m].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    [r, g, bl, 255]
}

/// L* (0 to 100), a* and b* (about -128 to 127) of an sRGB colour.
pub fn rgb_to_lab(c: Rgba8) -> [f32; 3] {
    let px = [0, 1, 2].map(|i| f32::from(c[i]) / 255.0);
    crate::mode::lab_of([px[0], px[1], px[2], 1.0])
}

/// The sRGB colour for L*a*b*, and whether it lies inside sRGB. A colour
/// outside is clipped to the nearest channel values (not gamut-mapped).
pub fn lab_to_rgb([l, a, b]: [f32; 3]) -> (Rgba8, bool) {
    let fy = (l + 16.0) / 116.0;
    let (fx, fz) = (fy + a / 500.0, fy - b / 200.0);
    let inverse = |t: f32| {
        if t * t * t > 216.0 / 24_389.0 {
            t * t * t
        } else {
            (116.0 * t - 16.0) * 27.0 / 24_389.0
        }
    };
    let (x, y, z) = (inverse(fx) * 0.9642, inverse(fy), inverse(fz) * 0.8249);
    let linear = [
        3.133_856 * x - 1.616_867 * y - 0.490_615 * z,
        -0.978_768 * x + 1.916_142 * y + 0.033_454 * z,
        0.071_945 * x - 0.228_991 * y + 1.405_243 * z,
    ];
    let inside = linear.iter().all(|v| (-0.001..=1.001).contains(v));
    let [r, g, bl] = linear.map(|v| (linear_to_srgb(v.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8);
    ([r, g, bl, 255], inside)
}

/// True for the 216 colours made of steps of 51, which every old web browser
/// could show without dithering.
pub fn is_web_safe(c: Rgba8) -> bool {
    c[..3].iter().all(|v| v % 51 == 0)
}

/// The nearest of the 216 web colours.
pub fn web_safe(c: Rgba8) -> Rgba8 {
    let step = |v: u8| ((u16::from(v) + 25) / 51 * 51) as u8;
    [step(c[0]), step(c[1]), step(c[2]), c[3]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_web_color_is_within_half_a_step() {
        for v in 0..=255u8 {
            let w = web_safe([v, 0, 255, 9]);
            assert!(is_web_safe(w) && w[0].abs_diff(v) <= 25, "{v} {w:?}");
            assert_eq!(w[1..], [0, 255, 9]);
        }
        assert!(!is_web_safe([50, 51, 0, 255]));
    }

    #[test]
    fn hsb_of_the_primary_colours() {
        assert_eq!(rgb_to_hsb([255, 0, 0, 255]), [0.0, 100.0, 100.0]);
        assert_eq!(rgb_to_hsb([0, 255, 0, 255]), [120.0, 100.0, 100.0]);
        assert_eq!(rgb_to_hsb([0, 0, 255, 255]), [240.0, 100.0, 100.0]);
        assert_eq!(rgb_to_hsb([128, 128, 128, 255])[1], 0.0);
    }

    #[test]
    fn hsb_round_trips_every_grid_colour() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(15) {
                for b in (0..=255).step_by(15) {
                    let c = [r as u8, g as u8, b as u8, 255];
                    assert_eq!(hsb_to_rgb(rgb_to_hsb(c)), c, "{c:?}");
                }
            }
        }
    }

    #[test]
    fn lab_of_white_black_and_mid_grey() {
        let white = rgb_to_lab([255, 255, 255, 255]);
        assert!((white[0] - 100.0).abs() < 0.1 && white[1].abs() < 0.5 && white[2].abs() < 0.5);
        assert!(rgb_to_lab([0, 0, 0, 255])[0].abs() < 0.1);
        let (grey, inside) = lab_to_rgb([50.0, 0.0, 0.0]);
        assert!(inside && grey[0].abs_diff(grey[1]) <= 1 && grey[1].abs_diff(grey[2]) <= 1);
    }

    #[test]
    fn lab_round_trips_and_flags_colours_outside_srgb() {
        for r in (0..=255).step_by(17) {
            for g in (0..=255).step_by(17) {
                for b in (0..=255).step_by(17) {
                    let c = [r as u8, g as u8, b as u8, 255];
                    let (back, inside) = lab_to_rgb(rgb_to_lab(c));
                    assert!(inside, "{c:?}");
                    for i in 0..3 {
                        assert!(back[i].abs_diff(c[i]) <= 1, "{c:?} -> {back:?}");
                    }
                }
            }
        }
        assert!(!lab_to_rgb([50.0, 120.0, -120.0]).1, "far outside sRGB");
    }
}
