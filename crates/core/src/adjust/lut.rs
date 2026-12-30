//! Adjustments that treat each channel on its own become lookup tables.
//!
//! A table samples the curve at `STEPS + 1` points and is read with linear
//! interpolation, so 16-bit pictures are not squeezed through 256 levels.

use super::curve::spline_fn;
use super::tone_table::{levels, table};
use super::{Adjustment, bright};

pub const STEPS: usize = 4096;
pub type Table = [f32; STEPS + 1];

/// Reads a table at `v` (0..1; values outside are held at the ends).
pub fn lookup(t: &Table, v: f32) -> f32 {
    let x = v.clamp(0.0, 1.0) * STEPS as f32;
    let i = (x as usize).min(STEPS - 1);
    t[i] + (t[i + 1] - t[i]) * (x - i as f32)
}

fn curve(points: &[(u8, u8)], eight: bool) -> Table {
    table(eight, spline_fn(points))
}

/// Runs a value through the channel's table, then the combined one.
fn chain(own: &Table, all: &Table) -> Table {
    std::array::from_fn(|i| lookup(all, own[i]))
}

/// Levels and Curves channel by channel: the one for all, then the others.
pub fn apart(adjustment: &Adjustment, eight: bool) -> Option<[Table; 5]> {
    match adjustment {
        Adjustment::Levels(all) => Some(all.map(|c| levels(c, eight))),
        Adjustment::Curves(all) => Some(std::array::from_fn(|i| curve(&all[i], eight))),
        _ => None,
    }
}

/// With `eight` for a picture of 8 bits, where every table ends in whole
/// numbers.
pub(super) fn tables(adjustment: &Adjustment, eight: bool) -> Option<[Table; 3]> {
    match adjustment {
        Adjustment::BrightnessContrast {
            brightness,
            contrast,
            legacy,
        } => {
            let of_shares = |f: &dyn Fn(f32) -> f32| table(false, |v| f(v / 255.0) * 255.0);
            let t = if *legacy {
                of_shares(&bright::legacy(*brightness, *contrast))
            } else {
                of_shares(&bright::modern(*brightness, *contrast))
            };
            Some([t; 3])
        }
        Adjustment::Levels(channels) => {
            let all = levels(channels[0], eight);
            Some(std::array::from_fn(|i| {
                chain(&levels(channels[i + 1], eight), &all)
            }))
        }
        Adjustment::Curves(curves) => {
            let all = curve(&curves[0], eight);
            Some(std::array::from_fn(|i| {
                chain(&curve(&curves[i + 1], eight), &all)
            }))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_curves_keep_every_value() {
        let t = curve(&[(0, 0), (255, 255)], false);
        for v in [0.0, 0.1234, 0.5, 0.987, 1.0] {
            assert!((lookup(&t, v) - v).abs() < 1e-5, "{v}");
        }
    }

    #[test]
    fn a_curve_resolves_finer_than_eight_bits() {
        let t = curve(&[(0, 0), (128, 100), (255, 255)], false);
        let (a, b) = (lookup(&t, 0.5000), lookup(&t, 0.5002));
        assert!(b > a, "{a} {b}");
        assert!(((b - a) * 255.0).fract() != 0.0 || (b - a) < 1.0 / 255.0);
    }
}
