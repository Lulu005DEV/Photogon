//! A large RGB space to pass through between two pictures that are not RGB,
//! so that no ink or Lab color is clipped to sRGB on the way. Its primaries
//! are ProPhoto's (ISO 22028-2) with a D50 white, its curve a power of 1.8.

use super::{Intent, Profile, ProfileError, Transform};
use crate::depth::Px;
use crate::rows::map;
use crate::space::lab::{numbers, stored};

pub(super) const TO_XYZ: [[f32; 3]; 3] = [
    [0.797_674_9, 0.135_191_7, 0.031_353_4],
    [0.288_040_2, 0.711_874_1, 0.000_085_7],
    [0.0, 0.0, 0.825_21],
];

const FROM_XYZ: [[f32; 3]; 3] = [
    [1.345_943_3, -0.255_607_5, -0.051_111_8],
    [-0.544_598_9, 1.508_167_3, 0.020_535_1],
    [0.0, 0.0, 1.211_812_8],
];

const WHITE: [f32; 3] = [0.9642, 1.0, 0.8249];

pub(super) fn decode(v: f32) -> f32 {
    v.max(0.0).powf(1.8)
}

pub(super) fn encode(v: f32) -> f32 {
    v.max(0.0).powf(1.0 / 1.8)
}

fn through(m: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
}

pub fn to_lab(px: &[Px]) -> Vec<Px> {
    let f = |t: f32| {
        if t > 216.0 / 24_389.0 {
            t.cbrt()
        } else {
            (24_389.0 / 27.0 * t + 16.0) / 116.0
        }
    };
    map(px, |p| {
        let xyz = through(&TO_XYZ, [p[0], p[1], p[2]].map(decode));
        let [x, y, z] = [0, 1, 2].map(|i| f(xyz[i] / WHITE[i]));
        stored([116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)], p[3])
    })
}

pub fn from_lab(px: &[Px]) -> Vec<Px> {
    let back = |t: f32| {
        if t * t * t > 216.0 / 24_389.0 {
            t * t * t
        } else {
            (116.0 * t - 16.0) * 27.0 / 24_389.0
        }
    };
    map(px, |p| {
        let [l, a, b] = numbers(*p);
        let y = (l + 16.0) / 116.0;
        let f = [y + a / 500.0, y, y - b / 200.0];
        let xyz = [0, 1, 2].map(|i| back(f[i]) * WHITE[i]);
        let [r, g, b] = through(&FROM_XYZ, xyz).map(|v| encode(v).min(1.0));
        [r, g, b, p[3]]
    })
}

/// Pixels of an RGB profile, into the wide space.
pub fn from_rgb(px: &mut [Px], profile: &Profile, intent: Intent) -> Result<(), ProfileError> {
    Transform::rgb(profile, &Profile::pro_photo(), intent)?.apply(px);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strong_lab_colors_survive_the_trip() {
        for lab in [
            [50.0, 0.0, 0.0],
            [62.0, -45.0, -50.0],
            [48.0, 75.0, -5.0],
            [90.0, -8.0, 95.0],
        ] {
            let p = stored(lab, 1.0);
            let back = numbers(to_lab(&from_lab(&[p]))[0]);
            let near = (0..3).all(|i| (back[i] - lab[i]).abs() < 0.3);
            assert!(near, "{lab:?} {back:?}");
        }
    }

    #[test]
    fn white_is_white_in_srgb_too() {
        let mut px = [[1.0; 4], [0.5, 0.5, 0.5, 1.0]];
        from_rgb(&mut px, &Profile::srgb(), Intent::RelativeColorimetric)
            .unwrap_or_else(|e| panic!("{e}"));
        let lab = to_lab(&px);
        assert!((lab[0][0] - 1.0).abs() < 0.005, "{lab:?}");
        assert!((numbers(lab[1])[0] - 53.4).abs() < 0.5, "{lab:?}");
    }
}
