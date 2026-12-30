//! The working colors: linear light with the primaries of Rec. 2020, which
//! hold more than a screen shows. And Oklab, for shifting a color by eye.

pub type Mat3 = [[f32; 3]; 3];

pub const ONE: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Linear sRGB to linear working colors, and back (ITU-R BT.2087).
pub const FROM_SRGB: Mat3 = [
    [0.627_404, 0.329_283, 0.043_313],
    [0.069_097, 0.919_540, 0.011_362],
    [0.016_391, 0.088_013, 0.895_595],
];
pub const TO_SRGB: Mat3 = [
    [1.660_491, -0.587_641, -0.072_85],
    [-0.124_55, 1.132_9, -0.008_349],
    [-0.018_151, -0.100_579, 1.118_73],
];
/// How much each working color adds to brightness.
pub const LUMA: [f32; 3] = [0.262_700, 0.677_998, 0.059_302];

pub fn to_xyz() -> Mat3 {
    [
        [0.636_958, 0.144_617, 0.168_881],
        [0.262_700, 0.677_998, 0.059_302],
        [0.0, 0.028_073, 1.060_985],
    ]
}

pub fn bradford() -> Mat3 {
    [
        [0.8951, 0.2664, -0.1614],
        [-0.7502, 1.7135, 0.0367],
        [0.0389, -0.0685, 1.0296],
    ]
}

pub fn times(m: &Mat3, c: [f32; 3]) -> [f32; 3] {
    m.map(|r| r[0] * c[0] + r[1] * c[1] + r[2] * c[2])
}

pub fn mul(a: &Mat3, b: &Mat3) -> Mat3 {
    a.map(|row| std::array::from_fn(|j| (0..3).map(|k| row[k] * b[k][j]).sum()))
}

/// The inverse, or `None` for a matrix that has none.
pub fn invert(m: &Mat3) -> Option<Mat3> {
    let cof = |r: usize, c: usize| {
        let (a, b) = ((r + 1) % 3, (r + 2) % 3);
        let (d, e) = ((c + 1) % 3, (c + 2) % 3);
        m[a][d] * m[b][e] - m[a][e] * m[b][d]
    };
    let det: f32 = (0..3).map(|j| m[0][j] * cof(0, j)).sum();
    if !det.is_finite() || det.abs() < 1e-12 {
        return None;
    }
    Some(std::array::from_fn(|i| {
        std::array::from_fn(|j| cof(j, i) / det)
    }))
}

pub fn luma(c: [f32; 3]) -> f32 {
    LUMA[0] * c[0] + LUMA[1] * c[1] + LUMA[2] * c[2]
}

/// Even steps for the eye out of even steps of light, also above white.
pub fn encode(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

pub fn decode(v: f32) -> f32 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Oklab (Björn Ottosson) from linear sRGB.
pub fn oklab([r, g, b]: [f32; 3]) -> [f32; 3] {
    let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
    let [l, m, s] = [l, m, s].map(f32::cbrt);
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

pub fn from_oklab([l, a, b]: [f32; 3]) -> [f32; 3] {
    let x = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let y = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let z = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let [x, y, z] = [x, y, z].map(|v| v * v * v);
    [
        4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
        -1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z,
        -0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z,
    ]
}

/// Lightness, colorfulness and hue in degrees.
pub fn lch(lab: [f32; 3]) -> [f32; 3] {
    let hue = lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0);
    [lab[0], lab[1].hypot(lab[2]), hue]
}

pub fn from_lch([l, c, h]: [f32; 3]) -> [f32; 3] {
    let (sin, cos) = h.to_radians().sin_cos();
    [l, c * cos, c * sin]
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The way from one hue to another, from -180 to 180 degrees.
pub fn hue_gap(from: f32, to: f32) -> f32 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let c = [0.2, 0.5, 0.8];
        for back in [
            times(&TO_SRGB, times(&FROM_SRGB, c)),
            from_oklab(oklab(c)),
            from_oklab(from_lch(lch(oklab(c)))),
            c.map(|v| decode(encode(v))),
        ] {
            assert!((0..3).all(|k| (back[k] - c[k]).abs() < 2e-4), "{back:?}");
        }
        assert!((luma(times(&FROM_SRGB, [1.0; 3])) - 1.0).abs() < 1e-3);
    }
}
