//! How Fill works for eight of the blend modes.
//!
//! With most modes Fill does what Opacity does. With Color Burn, Linear Burn,
//! Color Dodge, Linear Dodge, Vivid Light, Linear Light, Hard Mix and
//! Difference it weakens the layer's color before blending instead, so a
//! gentler version of the mode shows at full strength.

use super::{BlendMode, mix, over_with};

/// The color that changes nothing in this mode, for the modes whose Fill
/// pulls the layer towards it.
pub(super) fn neutral(mode: BlendMode) -> Option<f32> {
    use BlendMode as M;
    match mode {
        M::ColorBurn | M::LinearBurn => Some(1.0),
        M::ColorDodge | M::LinearDodge | M::Difference => Some(0.0),
        M::VividLight | M::LinearLight => Some(0.5),
        _ => None,
    }
}

/// Whether Fill weakens the color in this mode, rather than fading it.
pub fn weakens(mode: BlendMode) -> bool {
    mode == BlendMode::HardMix || neutral(mode).is_some()
}

/// Composites straight-alpha `src` over `dst`. `src[3]` already includes
/// `fill`, the layer's fill opacity.
pub fn over_filled(dst: [f32; 4], src: [f32; 4], mode: BlendMode, fill: f32) -> [f32; 4] {
    if fill >= 1.0 || fill <= 0.0 {
        return over_with(dst, src, mode, mix);
    }
    if mode == BlendMode::HardMix {
        return over_with(dst, src, mode, |_, b, s| {
            // A steep slope that turns into the hard edge as Fill nears 100 %.
            std::array::from_fn(|i| {
                let hit = ((b[i] - fill * (1.0 - s[i])) / (1.0 - fill)).clamp(0.0, 1.0);
                b[i] + (hit - b[i]) / fill
            })
        });
    }
    let Some(still) = neutral(mode) else {
        return over_with(dst, src, mode, mix);
    };
    over_with(dst, src, mode, |mode, b, s| {
        let hit = mix(mode, b, s.map(|v| still + fill * (v - still)));
        // The fill in the alpha would weaken it a second time.
        std::array::from_fn(|i| b[i] + (hit[i] - b[i]) / fill)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_weakens_the_color_before_a_burn() {
        let base = [0.5, 0.5, 0.5, 1.0];
        // Half of black, pulled to white: a burn with middle gray.
        let out = over_filled(base, [0.0, 0.0, 0.0, 0.5], BlendMode::ColorBurn, 0.5);
        assert!(out[0].abs() < 1e-5, "{out:?}");
        let out = over_filled(base, [0.0, 0.0, 0.0, 0.5], BlendMode::LinearBurn, 0.5);
        assert!(out[0].abs() < 1e-5, "{out:?}");
        // Multiply knows no such thing: half fill is half opacity.
        let out = over_filled(base, [0.0, 0.0, 0.0, 0.5], BlendMode::Multiply, 0.5);
        assert!((out[0] - 0.25).abs() < 1e-5, "{out:?}");
    }

    #[test]
    fn hard_mix_softens_with_less_fill() {
        let out = over_filled(
            [0.6, 0.6, 0.6, 1.0],
            [0.5, 0.5, 0.5, 0.5],
            BlendMode::HardMix,
            0.5,
        );
        assert!((out[0] - 0.7).abs() < 1e-5, "{out:?}");
    }

    #[test]
    fn on_an_empty_backdrop_the_color_stays() {
        let out = over_filled([0.0; 4], [0.2, 0.4, 0.6, 0.5], BlendMode::ColorDodge, 0.5);
        assert!((out[0] - 0.2).abs() < 1e-6 && (out[3] - 0.5).abs() < 1e-6);
    }
}
