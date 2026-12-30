//! How a ramp gets from one colour to the next: in which colour space, and
//! how gently it leaves and reaches each stop.
//!
//! The figures for Smooth were measured from pictures by the psd-tools
//! project (MIT). OKLab is Björn Ottosson's published colour space.

use serde::{Deserialize, Serialize};

/// The Method menu of a gradient.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Method {
    /// Mixes the stored values, the way every gradient did before 2022.
    #[default]
    Classic,
    /// Mixes the way the eye judges colours (OKLab).
    Perceptual,
    /// Mixes light.
    Linear,
    /// One smooth curve through all the stops.
    Smooth,
}

impl Method {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Perceptual, "Perceptual"),
        (Self::Linear, "Linear"),
        (Self::Classic, "Classic"),
        (Self::Smooth, "Smooth"),
    ];

    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|m| m.0 == self).map_or("", |m| m.1)
    }

    /// The colour `u` of the way from `a` to `b`.
    pub fn mix(self, a: [f32; 3], b: [f32; 3], u: f32) -> [f32; 3] {
        self.joined([a, a, b, b], [0.0, 1.0 - u, u, 0.0])
    }

    /// Four stops in a row mixed by these weights. Each number stays between
    /// those of the two in the middle.
    pub(super) fn joined(self, stops: [[f32; 3]; 4], weights: [f32; 4]) -> [f32; 3] {
        let line = |s: [[f32; 3]; 4]| -> [f32; 3] {
            std::array::from_fn(|i| {
                let sum: f32 = s.iter().zip(weights).map(|(c, w)| c[i] * w).sum();
                let (a, b) = (s[1][i], s[2][i]);
                sum.clamp(a.min(b), a.max(b))
            })
        };
        match self {
            Self::Classic => line(stops),
            Self::Linear => line(stops.map(|c| c.map(to_light))).map(from_light),
            Self::Perceptual | Self::Smooth => from_oklab(line(stops.map(to_oklab))),
        }
    }
}

fn to_light(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn from_light(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

fn through(m: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

pub(super) fn to_oklab(c: [f32; 3]) -> [f32; 3] {
    const CONES: [[f32; 3]; 3] = [
        [0.412_221_46, 0.536_332_55, 0.051_445_995],
        [0.211_903_5, 0.680_699_5, 0.107_396_96],
        [0.088_302_46, 0.281_718_85, 0.629_978_7],
    ];
    const LAB: [[f32; 3]; 3] = [
        [0.210_454_26, 0.793_617_8, -0.004_072_047],
        [1.977_998_5, -2.428_592_2, 0.450_593_7],
        [0.025_904_037, 0.782_771_77, -0.808_675_77],
    ];
    through(&LAB, through(&CONES, c.map(to_light)).map(f32::cbrt))
}

pub(super) fn from_oklab(c: [f32; 3]) -> [f32; 3] {
    const CONES: [[f32; 3]; 3] = [
        [1.0, 0.396_337_78, 0.215_803_76],
        [1.0, -0.105_561_346, -0.063_854_17],
        [1.0, -0.089_484_18, -1.291_485_5],
    ];
    const RGB: [[f32; 3]; 3] = [
        [4.076_741_7, -3.307_711_6, 0.230_969_94],
        [-1.268_438, 2.609_757_4, -0.341_319_4],
        [-0.004_196_086_3, -0.703_418_6, 1.707_614_7],
    ];
    through(&RGB, through(&CONES, c).map(|v| v * v * v)).map(from_light)
}

/// What each of four stops in a row counts for, `u` of the way between the two
/// in the middle. With a Smoothness (`smooth`, percent) the colors follow a
/// Catmull-Rom curve, on which the stops around those two have a say; without
/// it they go straight from one to the next.
pub(super) fn weights(u: f32, smooth: f32) -> [f32; 4] {
    let bend = (smooth / 100.0).clamp(0.0, 1.0);
    let (u2, u3) = (u * u, u * u * u);
    let curve = [
        2.0 * u2 - u3 - u,
        3.0 * u3 - 5.0 * u2 + 2.0,
        4.0 * u2 - 3.0 * u3 + u,
        u3 - u2,
    ];
    let line = [0.0, 1.0 - u, u, 0.0];
    std::array::from_fn(|i| line[i] + (curve[i] / 2.0 - line[i]) * bend)
}

/// `u` bent so that the point `mid` of the way along lands on one half.
pub(super) fn centred(u: f32, mid: f32) -> f32 {
    let mid = mid.clamp(0.01, 0.99);
    if u < mid {
        u / mid / 2.0
    } else {
        0.5 + (u - mid) / (1.0 - mid) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklab_goes_there_and_back() {
        for c in [[0.0; 3], [1.0; 3], [1.0, 0.0, 0.0], [0.2, 0.5, 0.9]] {
            let back = from_oklab(to_oklab(c));
            let off = (0..3).map(|i| (back[i] - c[i]).abs()).fold(0.0, f32::max);
            assert!(off < 0.002, "{c:?} {back:?}");
        }
    }

    #[test]
    fn each_method_meets_the_stops_and_differs_between_them() {
        let (red, blue) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        for (m, _) in Method::ALL {
            let start = m.mix(red, blue, 0.0);
            assert!(start[0] > 0.998 && start[2] < 0.03, "{m:?} {start:?}");
        }
        let middle = |m: Method| m.mix(red, blue, 0.5);
        assert_eq!(middle(Method::Classic), [0.5, 0.0, 0.5]);
        // Half the light is well above half the stored value.
        assert!((middle(Method::Linear)[0] - 0.735).abs() < 0.01);
        assert!(middle(Method::Perceptual)[1] > 0.2, "passes through mauve");
    }

    #[test]
    fn easing_and_midpoints() {
        assert_eq!(weights(0.25, 0.0), [0.0, 0.75, 0.25, 0.0]);
        // Between two stops alone the curve starts and ends gently.
        let [a, b, c, d] = weights(0.25, 100.0);
        assert!((c + d - 0.203_125).abs() < 1e-6 && (a + b + c + d - 1.0).abs() < 1e-6);
        assert_eq!(centred(0.25, 0.25), 0.5);
        assert_eq!(centred(1.0, 0.25), 1.0);
    }
}
