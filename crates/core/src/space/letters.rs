//! How the edges of letters are mixed with what lies below them.

use crate::cms::working;
use crate::depth::{Depth, Px};
use crate::doc::{Layer, LayerKind};
use crate::transfer::{linear_to_srgb, srgb_to_linear};

/// Type is mixed by amounts of light, bent with a gamma that keeps its strokes
/// from looking thin. Measured on type files by Photoshop 2026, where 1.45
/// leaves half a step of 255 (see `crates/compare/RESEARCH.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letters {
    gamma: f32,
    /// The picture's values are amounts of light already.
    light: bool,
}

impl Letters {
    /// The way for this layer: `None` if it is not type, or Color Settings
    /// says to mix type like everything else.
    pub fn of(layer: &Layer) -> Option<Self> {
        if !matches!(layer.props.kind, LayerKind::Text(_)) {
            return None;
        }
        Some(Self {
            gamma: working().type_gamma?,
            light: layer.pixels.depth() == Depth::Float,
        })
    }

    fn bent(self, v: f32) -> f32 {
        let light = if self.light { v } else { srgb_to_linear(v) };
        light.max(0.0).powf(1.0 / self.gamma)
    }

    fn back(self, v: f32) -> f32 {
        let light = v.powf(self.gamma);
        if self.light {
            light
        } else {
            linear_to_srgb(light)
        }
    }

    /// `src` over `dst`, where `solid` is what comes out if `src` covers the
    /// pixel whole.
    pub fn over(self, dst: Px, src: Px, solid: Px) -> Px {
        let (sa, below) = (src[3], dst[3] * (1.0 - src[3]));
        let alpha = sa + below;
        let mixed = |i: usize| {
            let sum = sa * self.bent(solid[i]) + below * self.bent(dst[i]);
            self.back(sum / alpha)
        };
        [mixed(0), mixed(1), mixed(2), alpha]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAY: Letters = Letters {
        gamma: 1.45,
        light: false,
    };

    /// Black on white, read off the PhotoCraft Corpus' `antialias-smooth.psd`.
    #[test]
    fn half_a_black_letter_on_white_is_lighter_than_half() {
        let half = [0.0, 0.0, 0.0, 128.0 / 255.0];
        let out = WAY.over([1.0; 4], half, [0.0, 0.0, 0.0, 1.0]);
        let step = (out[0] * 255.0).round();
        assert!((step - 162.0).abs() <= 1.0, "{step}");
    }

    #[test]
    fn on_nothing_it_keeps_its_color() {
        let red = [0.8, 0.1, 0.1, 0.4];
        let out = WAY.over([0.0; 4], red, [0.8, 0.1, 0.1, 1.0]);
        assert!(
            out.iter().zip(red).all(|(a, b)| (a - b).abs() < 1e-4),
            "{out:?}"
        );
    }
}
