//! Hue/Saturation: the Master sliders, the six colour ranges and Colorize.
//!
//! How the pieces fit together was worked out from pictures and from the
//! notes of the psd-tools project (MIT): Master lightness blends the whole
//! picture towards white or black, a range's lightness moves a colour towards
//! its own brightest or darkest channel, and saturation is a gain.

use super::color::Function;
use crate::color::{hsl_to_rgb, rgb_to_hsl};

/// Where a colour range starts to count, counts in full, stops counting in
/// full and ends, in degrees.
pub type Limits = [i16; 4];

/// Photoshop's limits for reds, yellows, greens, cyans, blues and magentas.
pub const LIMITS: [Limits; 6] = [
    [315, 345, 15, 45],
    [15, 45, 75, 105],
    [75, 105, 135, 165],
    [135, 165, 195, 225],
    [195, 225, 255, 285],
    [255, 285, 315, 345],
];

/// How much hue `h` (degrees) belongs to a range: 0 to 1.
pub fn range_weight(h: f32, limits: Limits) -> f32 {
    let from = f32::from(limits[0]);
    let around = |v: f32| (v - from).rem_euclid(360.0);
    let (at, full, fades, ends) = (
        around(h),
        around(f32::from(limits[1])),
        around(f32::from(limits[2])),
        around(f32::from(limits[3])),
    );
    if at < full {
        at / full
    } else if at <= fades {
        1.0
    } else if at < ends {
        (ends - at) / (ends - fades)
    } else {
        0.0
    }
}

/// What a saturation setting (-1 to 1) multiplies saturation by.
pub(crate) fn gain(saturation: f32) -> f32 {
    if saturation > 0.0 {
        1.0 / (1.0 - saturation).max(0.01)
    } else {
        1.0 + saturation
    }
}

/// `v` moved towards white (`by` above 0) or black.
pub(crate) fn lightened(v: f32, by: f32) -> f32 {
    if by >= 0.0 {
        v + (1.0 - v) * by
    } else {
        v * (1.0 + by)
    }
}

/// The six ranges: hue in degrees, saturation and lightness -1 to 1.
#[derive(Clone, Copy)]
struct Range {
    limits: Limits,
    shift: [f32; 3],
}

/// All ranges that change something.
pub(crate) struct Ranges(Vec<Range>);

/// What the ranges together do to one hue.
pub(crate) struct Shift {
    /// Degrees.
    pub hue: f32,
    /// What saturation is multiplied by.
    pub gain: f32,
    /// -1 to 1.
    pub lightness: f32,
}

impl Ranges {
    /// `shifts` and `limits` belong to reds, yellows, greens, cyans, blues and
    /// magentas.
    pub fn new(shifts: Option<&[[i32; 3]; 6]>, limits: Option<&[Limits; 6]>) -> Self {
        let limits = limits.unwrap_or(&LIMITS);
        let shifts = shifts.iter().flat_map(|s| s.iter()).zip(limits);
        let changed = shifts.filter(|(shift, _)| **shift != [0; 3]);
        Self(
            changed
                .map(|(shift, limits)| {
                    let [h, s, l] = shift.map(|v| v as f32);
                    Range {
                        limits: *limits,
                        shift: [h, s / 100.0, l / 100.0],
                    }
                })
                .collect(),
        )
    }

    pub fn any(&self) -> bool {
        !self.0.is_empty()
    }

    /// At a hue in degrees.
    pub fn at(&self, hue: f32) -> Shift {
        let mut sum = Shift {
            hue: 0.0,
            gain: 1.0,
            lightness: 0.0,
        };
        for r in &self.0 {
            let w = range_weight(hue, r.limits);
            sum.hue += w * r.shift[0];
            sum.gain += w * (gain(r.shift[1]) - 1.0);
            sum.lightness = (sum.lightness + w * r.shift[2]).clamp(-1.0, 1.0);
        }
        sum.gain = sum.gain.max(0.0);
        sum
    }
}

pub(super) fn colorize(hue: f32, saturation: f32, lightness: f32) -> Function {
    let hue = (hue / 360.0).rem_euclid(1.0);
    let s = (0.5 + saturation / 2.0).clamp(0.0, 1.0);
    Box::new(move |p| {
        let [r, g, b] = p.map(|v| v.clamp(0.0, 1.0));
        let l = (r.max(g).max(b) + r.min(g).min(b)) / 2.0;
        hsl_to_rgb(hue, s, lightened(l, lightness)).into()
    })
}

pub(super) fn function(master: [f32; 3], ranges: Ranges) -> Function {
    let [hue, saturation, lightness] = master;
    Box::new(move |p| {
        let mut p = p.map(|v| lightened(v.clamp(0.0, 1.0), lightness));
        let (h, _, _) = rgb_to_hsl(p[0], p[1], p[2]);
        let own = ranges.at(h * 360.0);
        let light = own.lightness;
        let end = if light >= 0.0 {
            p[0].max(p[1]).max(p[2])
        } else {
            p[0].min(p[1]).min(p[2])
        };
        p = p.map(|v| v + (end - v) * light.abs());
        let (_, s, l) = rgb_to_hsl(p[0], p[1], p[2]);
        let s = (s * gain(saturation)).clamp(0.0, 1.0) * own.gain;
        hsl_to_rgb(
            (h + (hue + own.hue) / 360.0).rem_euclid(1.0),
            s.clamp(0.0, 1.0),
            l,
        )
        .into()
    })
}

/// The gain in 32-bit pictures, which has steps of a 256th.
fn stepped(saturation: f32) -> f32 {
    if saturation <= 0.0 {
        return 1.0 - (-saturation * 256.0 + 1e-4).floor() / 256.0;
    }
    let steps = (saturation * 254.0 + 1e-4).floor();
    (65_280.0 / (255.0 - steps)).floor().min(32_767.0) / 256.0
}

/// Hue/Saturation of 32-bit pictures, where nothing is clipped: `master` is
/// degrees, and saturation and lightness from -1 to 1. The distance between
/// the strongest and the weakest channel grows round their middle.
pub(crate) fn toned(c: [f32; 3], master: [f32; 3], ranges: &Ranges) -> [f32; 3] {
    let ends = |c: [f32; 3]| (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let (hue, _, _) = rgb_to_hsl(c[0], c[1], c[2]);
    let own = ranges.at(hue * 360.0);
    let c = c.map(|v| lightened(v, master[2]));
    let (max, min) = ends(c);
    let end = if own.lightness >= 0.0 { max } else { min };
    let (max, min) = ends(c.map(|v| v + (end - v) * own.lightness.abs()));
    let (middle, apart) = (
        (max + min) / 2.0,
        (max - min) * stepped(master[1]) * own.gain,
    );
    let turned = (hue + (master[0] + own.hue) / 360.0).rem_euclid(1.0);
    let (r, g, b) = hsl_to_rgb(turned, 1.0, 0.5);
    [r, g, b].map(|v| middle + (v - 0.5) * apart)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.004)
    }

    #[test]
    fn neighbouring_ranges_share_the_hue_between_them() {
        assert_eq!(range_weight(0.0, LIMITS[0]), 1.0);
        let both = range_weight(30.0, LIMITS[0]) + range_weight(30.0, LIMITS[1]);
        assert!((both - 1.0).abs() < 1e-5);
        assert_eq!(range_weight(180.0, LIMITS[0]), 0.0);
        assert_eq!(range_weight(350.0, LIMITS[0]), 1.0);
        // A range of someone's own, across the join at 0 degrees.
        assert_eq!(range_weight(5.0, [350, 0, 10, 20]), 1.0);
        assert_eq!(range_weight(15.0, [350, 0, 10, 20]), 0.5);
        // No fade at all.
        assert_eq!(range_weight(40.0, [40, 40, 50, 50]), 1.0);
    }

    #[test]
    fn a_range_moves_only_its_colour_and_never_a_grey() {
        let mut shifts = [[0; 3]; 6];
        shifts[4] = [0, -100, 0];
        let f = function([0.0; 3], Ranges::new(Some(&shifts), None));
        let blue = f([0.1, 0.2, 0.9]);
        assert!((blue[0] - blue[2]).abs() < 0.1, "{blue:?}");
        assert!(close(f([0.9, 0.2, 0.1]), [0.9, 0.2, 0.1]));
        assert!(close(f([0.5; 3]), [0.5; 3]));
    }

    #[test]
    fn master_lightness_blends_to_white_and_black() {
        let half = |l| function([0.0, 0.0, l], Ranges::new(None, None))([0.8, 0.4, 0.2]);
        assert!(close(half(0.5), [0.9, 0.7, 0.6]), "{:?}", half(0.5));
        assert!(close(half(-0.5), [0.4, 0.2, 0.1]), "{:?}", half(-0.5));
    }

    #[test]
    fn a_ranges_lightness_moves_a_colour_to_its_own_ends() {
        let mut shifts = [[0; 3]; 6];
        shifts[0] = [0, 0, 100];
        let up = function([0.0; 3], Ranges::new(Some(&shifts), None))([0.8, 0.2, 0.2]);
        assert!(close(up, [0.8; 3]), "{up:?}");
        shifts[0] = [0, 0, -100];
        let down = function([0.0; 3], Ranges::new(Some(&shifts), None))([0.8, 0.2, 0.2]);
        assert!(close(down, [0.2; 3]), "{down:?}");
    }
}
