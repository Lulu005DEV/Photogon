//! Match Color (basic): the colours of one picture moved towards those of
//! another by matching the average and spread of brightness and of the two
//! colour differences. It works in a plain luma and colour-difference space,
//! not Lab, and has no layer or selection options for the source. With no
//! other picture as its source (the same figures twice) the settings change
//! the picture itself.

use serde::{Deserialize, Serialize};

use super::color::Function;
use crate::depth::Px;

/// Average and spread of brightness, blue minus brightness and red minus
/// brightness over a picture.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    pub mean: [f32; 3],
    pub std: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Matched {
    pub source: Stats,
    pub target: Stats,
    /// 0 to 200: how much of the brightness match is applied.
    pub luminance: i32,
    /// 0 to 200: how much of the colour match is applied.
    pub intensity: i32,
    /// 0 to 100: how much of the original comes back.
    pub fade: i32,
    /// Removes the target's colour cast instead of copying the source's.
    pub neutralize: bool,
}

impl Stats {
    pub const FLAT: Self = Self {
        mean: [0.5, 0.0, 0.0],
        std: [0.25, 0.1, 0.1],
    };
}

fn space(c: [f32; 3]) -> [f32; 3] {
    let l = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    [l, c[2] - l, c[0] - l]
}

/// The statistics of the visible pixels of `pixels`.
pub fn stats_of(pixels: &[Px]) -> Stats {
    // Large pictures are sampled; the average does not need every pixel.
    let step = (pixels.len() / 1_000_000).max(1);
    let (mut n, mut sum, mut sq) = (0.0f64, [0.0f64; 3], [0.0f64; 3]);
    for p in pixels.iter().step_by(step).filter(|p| p[3] > 0.0) {
        let y = space([p[0], p[1], p[2]]);
        n += 1.0;
        for i in 0..3 {
            sum[i] += f64::from(y[i]);
            sq[i] += f64::from(y[i]) * f64::from(y[i]);
        }
    }
    if n < 1.0 {
        return Stats::FLAT;
    }
    let mean: [f64; 3] = sum.map(|s| s / n);
    Stats {
        mean: mean.map(|m| m as f32),
        std: std::array::from_fn(|i| (sq[i] / n - mean[i] * mean[i]).max(0.0).sqrt() as f32),
    }
}

/// Brightness, strength of color, cast and fade of a picture on its own.
fn alone(m: Matched) -> Function {
    let [light, color, fade] = [m.luminance, m.intensity, m.fade].map(|v| v as f32 / 100.0);
    let cast = if m.neutralize {
        m.target.mean
    } else {
        [0.0; 3]
    };
    Box::new(move |p| {
        let y = space(p);
        let l = y[0] * light;
        let (b, r) = (l + (y[1] - cast[1]) * color, l + (y[2] - cast[2]) * color);
        let g = (l - 0.299 * r - 0.114 * b) / 0.587;
        let made = [r, g, b].map(|c| c.clamp(0.0, 1.0));
        std::array::from_fn(|i| made[i] + (p[i] - made[i]) * fade.clamp(0.0, 1.0))
    })
}

pub(super) fn function(m: Matched) -> Function {
    if m.source == m.target {
        return alone(m);
    }
    let strength = [m.luminance, m.intensity, m.intensity].map(|v| v as f32 / 100.0);
    let fade = (m.fade as f32 / 100.0).clamp(0.0, 1.0);
    let ratio: [f32; 3] =
        std::array::from_fn(|i| (m.source.std[i] / m.target.std[i].max(1e-3)).clamp(0.2, 5.0));
    Box::new(move |p| {
        let y = space(p);
        let out: [f32; 3] = std::array::from_fn(|i| {
            let goal = if m.neutralize && i > 0 {
                0.0
            } else {
                m.source.mean[i]
            };
            let matched = goal + (y[i] - m.target.mean[i]) * ratio[i];
            y[i] + (matched - y[i]) * strength[i]
        });
        let (l, b, r) = (out[0], out[1] + out[0], out[2] + out[0]);
        let g = (l - 0.299 * r - 0.114 * b) / 0.587;
        let matched = [r, g, b].map(|c| c.clamp(0.0, 1.0));
        std::array::from_fn(|i| matched[i] + (p[i] - matched[i]) * fade)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(colour: [f32; 3]) -> Vec<Px> {
        (0..100)
            .map(|i| {
                let v = 0.3 + 0.4 * (i as f32 / 99.0);
                [colour[0] * v, colour[1] * v, colour[2] * v, 1.0]
            })
            .collect()
    }

    #[test]
    fn a_grey_picture_takes_on_the_cast_of_a_warm_one() {
        let source = stats_of(&picture([1.0, 0.7, 0.4]));
        let target = stats_of(&picture([0.6, 0.6, 0.6]));
        let f = function(Matched {
            source,
            target,
            luminance: 100,
            intensity: 100,
            fade: 0,
            neutralize: false,
        });
        let out = f([0.5, 0.5, 0.5]);
        assert!(out[0] > out[2], "warmer: {out:?}");
    }

    #[test]
    fn full_fade_and_zero_strength_change_nothing() {
        let (source, target) = (stats_of(&picture([1.0, 0.7, 0.4])), Stats::FLAT);
        let faded = function(Matched {
            source,
            target,
            luminance: 100,
            intensity: 100,
            fade: 100,
            neutralize: false,
        });
        let p = [0.3, 0.5, 0.7];
        faded(p)
            .iter()
            .zip(p)
            .for_each(|(a, b)| assert!((a - b).abs() < 1e-5));
        let none = function(Matched {
            source,
            target,
            luminance: 0,
            intensity: 0,
            fade: 0,
            neutralize: false,
        });
        none(p)
            .iter()
            .zip(p)
            .for_each(|(a, b)| assert!((a - b).abs() < 1e-4));
    }

    #[test]
    fn a_picture_on_its_own_is_brightened_and_made_stronger() {
        let own = stats_of(&picture([0.8, 0.6, 0.4]));
        let set = Matched {
            source: own,
            target: own,
            luminance: 100,
            intensity: 100,
            fade: 0,
            neutralize: false,
        };
        let p = [0.4, 0.3, 0.2];
        let same = function(set)(p);
        assert!((0..3).all(|i| (same[i] - p[i]).abs() < 1e-5), "{same:?}");
        let light = function(Matched {
            luminance: 150,
            ..set
        })(p);
        assert!(light[1] > 0.42, "{light:?}");
        let strong = function(Matched {
            intensity: 200,
            ..set
        })(p);
        assert!(strong[0] - strong[2] > 0.38, "{strong:?}");
        let plain = function(Matched {
            neutralize: true,
            ..set
        })(own_middle(own));
        assert!((plain[0] - plain[2]).abs() < 1e-4, "{plain:?}");
    }

    fn own_middle(s: Stats) -> [f32; 3] {
        let [l, b, r] = s.mean;
        let (r, b) = (l + r, l + b);
        [r, (l - 0.299 * r - 0.114 * b) / 0.587, b]
    }

    #[test]
    fn neutralize_removes_a_colour_cast() {
        let target = stats_of(&picture([1.0, 0.7, 0.4]));
        let f = function(Matched {
            source: Stats::FLAT,
            target,
            luminance: 100,
            intensity: 100,
            fade: 0,
            neutralize: true,
        });
        let out = f([0.5, 0.35, 0.2]);
        assert!((out[0] - out[2]).abs() < 0.05, "{out:?}");
    }
}
