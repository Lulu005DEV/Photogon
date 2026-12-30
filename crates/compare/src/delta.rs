//! CIEDE2000: how far apart two colors look. 1 is about the least that shows
//! side by side. From "The CIEDE2000 Color-Difference Formula: Implementation
//! Notes, Supplementary Test Data, and Mathematical Observations" (Sharma, Wu
//! and Dalal, 2005).

use std::f64::consts::TAU;

/// Lightness from 0 to 100, a and b.
pub type Lab = [f64; 3];

/// 25 to the 7th power.
const BASE: f64 = 6_103_515_625.0;

fn hue(a: f64, b: f64) -> f64 {
    if a == 0.0 && b == 0.0 {
        0.0
    } else {
        b.atan2(a).rem_euclid(TAU)
    }
}

/// The part of 1 that chroma to the 7th power makes up.
fn share(chroma: f64) -> f64 {
    let c7 = chroma.powi(7);
    (c7 / (c7 + BASE)).sqrt()
}

/// The mean of two hues, the short way around.
fn mean_hue(h1: f64, h2: f64, gray: bool) -> f64 {
    let half = TAU / 2.0;
    if gray {
        h1 + h2
    } else if (h1 - h2).abs() <= half {
        (h1 + h2) / 2.0
    } else if h1 + h2 < TAU {
        (h1 + h2) / 2.0 + half
    } else {
        (h1 + h2) / 2.0 - half
    }
}

pub fn difference([l1, a1, b1]: Lab, [l2, a2, b2]: Lab) -> f64 {
    let mean = (a1.hypot(b1) + a2.hypot(b2)) / 2.0;
    let g = 1.5 - 0.5 * share(mean);
    let (c1, c2) = ((a1 * g).hypot(b1), (a2 * g).hypot(b2));
    let (h1, h2) = (hue(a1 * g, b1), hue(a2 * g, b2));
    let gray = c1 * c2 == 0.0;

    let turn = if gray {
        0.0
    } else {
        (h2 - h1 + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0
    };
    let (dl, dc) = (l2 - l1, c2 - c1);
    let dh = 2.0 * (c1 * c2).sqrt() * (turn / 2.0).sin();

    let (l, c) = ((l1 + l2) / 2.0, (c1 + c2) / 2.0);
    let h = mean_hue(h1, h2, gray);
    let wave = |times: f64, shift: f64| (h * times - shift.to_radians()).cos();
    let t = 1.0 - 0.17 * wave(1.0, 30.0) + 0.24 * wave(2.0, 0.0) + 0.32 * wave(3.0, -6.0)
        - 0.20 * wave(4.0, 63.0);
    let away = (l - 50.0).powi(2);
    let sl = 1.0 + 0.015 * away / (20.0 + away).sqrt();
    let sc = 1.0 + 0.045 * c;
    let sh = 1.0 + 0.015 * c * t;
    let blue = (-((h.to_degrees() - 275.0) / 25.0).powi(2)).exp();
    let rt = -2.0 * share(c) * (60_f64.to_radians() * blue).sin();

    let (l, c, h) = (dl / sl, dc / sc, dh / sh);
    (l * l + c * c + h * h + rt * c * h).max(0.0).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pairs from table 1 of the paper, with the differences it gives.
    const PAIRS: [(Lab, Lab, f64); 14] = [
        ([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485], 2.0425),
        ([50.0, 3.1571, -77.2803], [50.0, 0.0, -82.7485], 2.8615),
        ([50.0, -1.3802, -84.2814], [50.0, 0.0, -82.7485], 1.0000),
        ([50.0, 0.0, 0.0], [50.0, -1.0, 2.0], 2.3669),
        ([50.0, 2.4900, -0.0010], [50.0, -2.4900, 0.0009], 7.1792),
        ([50.0, 2.4900, -0.0010], [50.0, -2.4900, 0.0011], 7.2195),
        ([50.0, 2.5, 0.0], [73.0, 25.0, -18.0], 27.1492),
        ([50.0, 2.5, 0.0], [56.0, -27.0, -3.0], 31.9030),
        ([50.0, 2.5, 0.0], [50.0, 3.2592, 0.3350], 1.0000),
        (
            [60.2574, -34.0099, 36.2677],
            [60.4626, -34.1751, 39.4387],
            1.2644,
        ),
        (
            [22.7233, 20.0904, -46.6940],
            [23.0331, 14.9730, -42.5619],
            2.0373,
        ),
        (
            [90.8027, -2.0831, 1.4410],
            [91.1528, -1.6435, 0.0447],
            1.4441,
        ),
        (
            [90.9257, -0.5406, -0.9208],
            [88.6381, -0.8985, -0.7239],
            1.5381,
        ),
        (
            [2.0776, 0.0795, -1.1350],
            [0.9033, -0.0636, -0.5514],
            0.9082,
        ),
    ];

    #[test]
    fn the_paper_s_own_pairs_come_out_as_it_says() {
        for (a, b, wanted) in PAIRS {
            for got in [difference(a, b), difference(b, a)] {
                assert!((got - wanted).abs() < 1e-4, "{a:?} {b:?}: {got}");
            }
        }
    }
}
