//! Replace Color: every colour near a sampled one is moved by a Hue,
//! Saturation and Lightness shift, fading out with distance.

use serde::{Deserialize, Serialize};

use super::color::Function;
use super::hue_sat;
use crate::color::{Rgba8, to_f32};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replace {
    pub sample: Rgba8,
    /// 0 to 200: how far from the sample a colour can be and still change.
    pub fuzziness: i32,
    pub hue: i32,
    pub saturation: i32,
    pub lightness: i32,
}

impl Default for Replace {
    fn default() -> Self {
        Self {
            sample: [128, 128, 128, 255],
            fuzziness: 40,
            hue: 0,
            saturation: 0,
            lightness: 0,
        }
    }
}

impl Replace {
    /// How much of the shift a colour gets, 0 (none) to 1 (all of it).
    pub fn weight(&self, p: [f32; 3]) -> f32 {
        let c = to_f32(self.sample);
        let reach = (self.fuzziness as f32 / 200.0).clamp(0.0, 1.0) * 1.2;
        // Green counts most to the eye, blue least.
        let d = ((p[0] - c[0]).powi(2) * 0.3
            + (p[1] - c[1]).powi(2) * 0.59
            + (p[2] - c[2]).powi(2) * 0.11)
            .sqrt();
        (1.0 - (d - reach * 0.5) / (reach * 0.5).max(1e-4)).clamp(0.0, 1.0)
    }
}

pub(super) fn function(r: Replace) -> Function {
    let unit = |v: i32| (v as f32 / 100.0).clamp(-1.0, 1.0);
    let master = [r.hue as f32, unit(r.saturation), unit(r.lightness)];
    let shift = hue_sat::function(master, hue_sat::Ranges::new(None, None));
    Box::new(move |p| {
        let weight = r.weight(p);
        if weight <= 0.0 {
            return p;
        }
        let moved = shift(p);
        std::array::from_fn(|i| p[i] + (moved[i] - p[i]) * weight)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_colours_near_the_sample_change() {
        let f = function(Replace {
            sample: [200, 40, 40, 255],
            fuzziness: 60,
            hue: 120,
            ..Replace::default()
        });
        let near = f([0.78, 0.17, 0.17]);
        assert!(near[1] > near[0], "red became {near:?}");
        let far = [0.1, 0.2, 0.9];
        assert_eq!(f(far), far);
    }
}
