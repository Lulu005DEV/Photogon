//! The eyedroppers of Levels and Curves, the Auto buttons, and the presets.
//! Values are 0 to 255 per channel, as read from the picture.

use super::{Adjustment, CurvePoints, Histogram, LevelsChannel, auto_tone};

/// Which tone an eyedropper sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Black,
    Gray,
    White,
}

/// Sets each of red, green and blue so `sample` becomes black, mid grey or
/// white. The combined channel (index 0) is left alone.
pub fn levels_dropper(all: &mut [LevelsChannel; 5], tone: Tone, sample: [u8; 3]) {
    for (i, &v) in sample.iter().enumerate() {
        let c = &mut all[i + 1];
        match tone {
            Tone::Black => c.black = v.min(c.white.saturating_sub(1)),
            Tone::White => c.white = v.max(c.black.saturating_add(1)),
            Tone::Gray => {
                let span = f32::from(c.white.saturating_sub(c.black)).max(1.0);
                let t = ((f32::from(v) - f32::from(c.black)) / span).clamp(0.02, 0.98);
                // Output is t^(1/gamma); make that one half.
                c.gamma = (t.ln() / 0.5f32.ln()).clamp(0.1, 10.0);
            }
        }
    }
}

/// Moves red, green and blue curves so `sample` maps to black, mid grey or
/// white.
pub fn curves_dropper(all: &mut [CurvePoints; 5], tone: Tone, sample: [u8; 3]) {
    for (i, &v) in sample.iter().enumerate() {
        let points = &mut all[i + 1];
        match tone {
            Tone::Black => {
                points.retain(|p| p.0 > v);
                points.insert(0, (v, 0));
            }
            Tone::White => {
                points.retain(|p| p.0 < v);
                points.push((v, 255));
            }
            Tone::Gray => {
                points.retain(|p| p.0.abs_diff(v) > 6);
                let at = points.partition_point(|p| p.0 < v);
                points.insert(at, (v, 128));
            }
        }
    }
}

/// A curve that does what these levels do: its two ends, and when the
/// midtones are moved, three points between them.
pub fn curve_from_levels(c: &LevelsChannel) -> CurvePoints {
    let (black, white) = (f32::from(c.black), f32::from(c.white));
    let (low, high) = (f32::from(c.out_black), f32::from(c.out_white));
    let gamma = c.gamma.clamp(0.1, 10.0);
    let mut points = vec![(c.black, c.out_black)];
    if (gamma - 1.0).abs() > 0.01 {
        for k in 1..4 {
            let t = k as f32 / 4.0;
            let x = (black + (white - black) * t).round() as u8;
            let y = (low + (high - low) * t.powf(1.0 / gamma)).round() as u8;
            if x > points[points.len() - 1].0 && x < c.white {
                points.push((x, y));
            }
        }
    }
    points.push((c.white, c.out_white));
    points
}

/// Auto for the Levels dialog: each channel stretched to its own ends.
pub fn auto_levels(h: &Histogram) -> [LevelsChannel; 5] {
    match auto_tone(h) {
        Adjustment::Levels(all) => all,
        _ => [LevelsChannel::default(); 5],
    }
}

/// Auto for the Curves dialog: the same stretch, as curves.
pub fn auto_curves(h: &Histogram) -> [CurvePoints; 5] {
    let all = auto_levels(h);
    std::array::from_fn(|i| curve_from_levels(&all[i]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adjust::spline_fn;

    #[test]
    fn grey_dropper_sends_the_sample_to_the_middle() {
        let mut all = [LevelsChannel::default(); 5];
        levels_dropper(&mut all, Tone::Gray, [60, 128, 200]);
        let out = |c: &LevelsChannel, v: f32| (v / 255.0).powf(1.0 / c.gamma) * 255.0;
        assert!((out(&all[1], 60.0) - 127.5).abs() < 2.0);
        assert!((out(&all[2], 128.0) - 127.5).abs() < 2.0);
        assert!((out(&all[3], 200.0) - 127.5).abs() < 2.0);
    }

    #[test]
    fn black_and_white_droppers_never_cross() {
        let mut all = [LevelsChannel::default(); 5];
        levels_dropper(&mut all, Tone::White, [20, 20, 20]);
        levels_dropper(&mut all, Tone::Black, [200, 10, 10]);
        assert!(all[1].black < all[1].white);
        assert_eq!((all[2].black, all[2].white), (10, 20));
    }

    #[test]
    fn curve_droppers_pin_the_sample() {
        let line = || vec![(0u8, 0u8), (255, 255)];
        let mut all = [line(), line(), line(), line(), line()];
        curves_dropper(&mut all, Tone::Black, [30, 30, 30]);
        curves_dropper(&mut all, Tone::White, [220, 220, 220]);
        curves_dropper(&mut all, Tone::Gray, [100, 100, 100]);
        let f = spline_fn(&all[1]);
        assert!(f(30.0) < 1.0);
        assert!(f(220.0) > 254.0);
        assert!((f(100.0) - 128.0).abs() < 2.0);
    }

    #[test]
    fn levels_as_a_curve_agree() {
        let c = LevelsChannel {
            black: 20,
            white: 230,
            gamma: 1.6,
            ..LevelsChannel::default()
        };
        let f = spline_fn(&curve_from_levels(&c));
        let level = |v: f32| {
            let t = ((v - 20.0) / 210.0).clamp(0.0, 1.0);
            t.powf(1.0 / 1.6) * 255.0
        };
        assert!(
            (f(125.0) - level(125.0)).abs() < 2.0,
            "{} {}",
            f(125.0),
            level(125.0)
        );
        assert!(f(10.0) < 1.0 && f(240.0) > 254.0);
    }
}
