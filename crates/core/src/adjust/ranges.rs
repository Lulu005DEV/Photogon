//! Black & White with six sliders, and its tint.

use super::color::Function;
use crate::blend::set_lum;
use crate::color::{Rgba8, rgb_to_hsl, to_f32};

/// Colours a grey result with `tint`, at the grey's own brightness.
pub(super) fn tinted(grey: Function, tint: Rgba8) -> Function {
    let t = to_f32(tint);
    Box::new(move |p| set_lum([t[0], t[1], t[2]], grey(p)[0].clamp(0.0, 1.0)))
}

/// Grey from the six colour sliders (reds, yellows, greens, cyans, blues,
/// magentas, in percent). Grey pixels stay as they are; a pure colour becomes
/// its slider's share of white, and hues between two colours a mix of both.
pub(super) fn black_white(weights: [i32; 6]) -> Function {
    Box::new(move |p| {
        let max = p[0].max(p[1]).max(p[2]);
        let min = p[0].min(p[1]).min(p[2]);
        let (h, _, _) = rgb_to_hsl(
            p[0].clamp(0.0, 1.0),
            p[1].clamp(0.0, 1.0),
            p[2].clamp(0.0, 1.0),
        );
        let at = h * 6.0;
        let i = at.floor();
        let share = |i: f32| weights[(i as usize) % 6] as f32 / 100.0;
        let share = share(i) + (share(i + 1.0) - share(i)) * (at - i);
        [(min + (max - min) * share).clamp(0.0, max.max(1.0)); 3]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_sliders_set_the_grey_of_each_colour() {
        let f = black_white([40, 60, 40, 60, 20, 80]);
        assert!((f([1.0, 0.0, 0.0])[0] - 0.4).abs() < 1e-4);
        assert!((f([0.0, 0.0, 1.0])[0] - 0.2).abs() < 1e-4);
        assert!((f([1.0, 1.0, 0.0])[0] - 0.6).abs() < 1e-4);
        assert!((f([1.0, 0.5, 0.0])[0] - 0.5).abs() < 1e-4, "halfway");
        assert_eq!(f([0.3; 3]), [0.3; 3]);
        let sepia = tinted(black_white([40, 60, 40, 60, 20, 80]), [225, 211, 179, 255])([0.5; 3]);
        assert!(sepia[0] > sepia[1] && sepia[1] > sepia[2]);
        let white = tinted(black_white([40, 60, 40, 60, 20, 80]), [225, 211, 179, 255])([1.0; 3]);
        assert!(white.iter().all(|v| *v > 0.999), "{white:?}");
    }
}
