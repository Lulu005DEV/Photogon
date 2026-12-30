//! White balance: from a color temperature and a tint to factors and back.
//! The temperature follows the published formulas for daylight and for glowing
//! bodies; the tint counts across that line, in steps of 1/3000.

use super::space::{Mat3, bradford, invert, mul, times};

/// The place of a light on the CIE 1931 chart.
pub type Xy = [f32; 2];

pub const D65: Xy = [0.312_7, 0.329_0];

fn uv([x, y]: Xy) -> [f32; 2] {
    let d = (-2.0 * x + 12.0 * y + 3.0).max(1e-6);
    [4.0 * x / d, 6.0 * y / d]
}

fn xy([u, v]: [f32; 2]) -> Xy {
    let d = (2.0 * u - 8.0 * v + 4.0).max(1e-6);
    [3.0 * u / d, 2.0 * v / d]
}

/// Daylight above 4000 K (CIE), glowing bodies below (Kim and others), joined
/// smoothly between.
fn line(kelvin: f32) -> Xy {
    let k = kelvin.clamp(1667.0, 25_000.0);
    let t = 1000.0 / k;
    let day = {
        let x = if k <= 7000.0 {
            0.244_063 + t * (0.099_11 + t * (2.967_8 - t * 4.607))
        } else {
            0.237_04 + t * (0.247_48 + t * (1.901_8 - t * 2.006_4))
        };
        [x, -3.0 * x * x + 2.870 * x - 0.275]
    };
    let glow = {
        let x = if k <= 4000.0 {
            0.179_910 + t * (0.877_695_6 - t * (0.234_358_9 + t * 0.266_123_9))
        } else {
            0.240_39 + t * (0.222_634_7 + t * (2.107_038 - t * 3.025_847))
        };
        let y = if k <= 2222.0 {
            ((-1.106_381_4 * x - 1.348_110_2) * x + 2.185_558_3) * x - 0.202_196_8
        } else if k <= 4000.0 {
            ((-0.954_947_6 * x - 1.374_185_9) * x + 2.091_37) * x - 0.167_488_7
        } else {
            ((3.081_758 * x - 5.873_387) * x + 3.751_13) * x - 0.370_014_8
        };
        [x, y]
    };
    let s = ((k - 4000.0) / 1000.0).clamp(0.0, 1.0);
    [
        glow[0] + (day[0] - glow[0]) * s,
        glow[1] + (day[1] - glow[1]) * s,
    ]
}

/// Which way is across the line at this temperature.
fn across(kelvin: f32) -> [f32; 2] {
    let (a, b) = (uv(line(kelvin * 0.98)), uv(line(kelvin * 1.02)));
    let (du, dv) = (b[0] - a[0], b[1] - a[1]);
    let long = du.hypot(dv).max(1e-9);
    [-dv / long, du / long]
}

pub fn light(kelvin: f32, tint: f32) -> Xy {
    let (at, n) = (uv(line(kelvin)), across(kelvin));
    // A higher tint corrects a greener light.
    let d = tint / 3000.0;
    xy([at[0] + n[0] * d, at[1] + n[1] * d])
}

/// Temperature and tint of a light.
pub fn name(of: Xy) -> [f32; 2] {
    let p = uv(of);
    let away = |k: f32| {
        let q = uv(line(k));
        (q[0] - p[0]).hypot(q[1] - p[1])
    };
    let mut best = 6500.0;
    for i in 0..=300 {
        let k = 1_000_000.0 / (40.0 + i as f32 * 1.85);
        if away(k) < away(best) {
            best = k;
        }
    }
    for step in [1.01f32, 1.003, 1.001, 1.0003] {
        for k in [
            best / step,
            best * step,
            best / step / step,
            best * step * step,
        ] {
            if away(k) < away(best) {
                best = k;
            }
        }
    }
    let (at, n) = (uv(line(best)), across(best));
    let d = (p[0] - at[0]) * n[0] + (p[1] - at[1]) * n[1];
    [best, (d * 3000.0).clamp(-150.0, 150.0)]
}

fn xyz([x, y]: Xy) -> [f32; 3] {
    let y = y.max(1e-6);
    [x / y, 1.0, (1.0 - x - y) / y]
}

/// The matrix, in linear working colors, that makes what is white under `from`
/// look as white as D65 does. (Bradford's published cone responses.)
pub fn adapt(from: Xy, to: Xy) -> Mat3 {
    let cones = bradford();
    let (a, b) = (times(&cones, xyz(from)), times(&cones, xyz(to)));
    let gain: Mat3 = [
        [b[0] / a[0], 0.0, 0.0],
        [0.0, b[1] / a[1], 0.0],
        [0.0, 0.0, b[2] / a[2]],
    ];
    let back = invert(&cones).unwrap_or(super::space::ONE);
    let to_xyz = super::space::to_xyz();
    let from_xyz = invert(&to_xyz).unwrap_or(super::space::ONE);
    mul(&from_xyz, &mul(&back, &mul(&gain, &mul(&cones, &to_xyz))))
}

/// The light that a relative temperature and tint (-100 to 100) correct for.
/// Plus is warmer, as if the light had been bluer than it was.
pub fn relative(temp: f32, tint: f32) -> Xy {
    // Even steps in 1/K look even.
    let mired = 1_000_000.0 / 6504.0 - temp * 0.75;
    light(1_000_000.0 / mired.max(40.0), tint * 0.6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_is_known_by_its_name() {
        for (k, t) in [
            (3200.0, 10.0),
            (5000.0, 0.0),
            (6500.0, -20.0),
            (9500.0, 30.0),
        ] {
            let [a, b] = name(light(k, t));
            assert!((a / k - 1.0).abs() < 0.01, "{k}: {a}");
            assert!((b - t).abs() < 1.5, "{t}: {b}");
        }
        let [k, t] = name(D65);
        assert!((k - 6504.0).abs() < 60.0 && t.abs() < 12.0, "{k} {t}");
    }

    #[test]
    fn a_warmer_setting_adds_red_and_takes_blue() {
        let m = adapt(relative(50.0, 0.0), D65);
        let white = times(&m, [1.0; 3]);
        assert!(white[0] > 1.05 && white[2] < 0.95, "{white:?}");
        let same = times(&adapt(D65, D65), [0.3, 0.5, 0.7]);
        assert!((same[0] - 0.3).abs() < 1e-5 && (same[2] - 0.7).abs() < 1e-5);
    }
}
