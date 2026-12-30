//! Blend modes and the "source over backdrop" operator.

mod any;
mod fill;
mod mode;
mod nonseparable;
mod separable;

pub use any::over_filled_by;
pub use fill::{over_filled, weakens};
pub use mode::BlendMode;
pub(crate) use nonseparable::set_lum;

/// The blended colour of source over backdrop, before alpha is applied.
pub fn mix(mode: BlendMode, backdrop: [f32; 3], source: [f32; 3]) -> [f32; 3] {
    match nonseparable::mix(mode, backdrop, source) {
        Some(c) => c,
        None => [0, 1, 2].map(|i| separable::channel(mode, backdrop[i], source[i])),
    }
}

/// Composites straight-alpha `src` over straight-alpha `dst`. `src[3]` must
/// already include layer opacity and mask.
#[inline]
pub fn over(dst: [f32; 4], src: [f32; 4], mode: BlendMode) -> [f32; 4] {
    over_with(dst, src, mode, mix)
}

/// `over`, with the blended colour worked out by `mix`.
#[inline]
fn over_with(
    dst: [f32; 4],
    src: [f32; 4],
    mode: BlendMode,
    mix: impl Fn(BlendMode, [f32; 3], [f32; 3]) -> [f32; 3],
) -> [f32; 4] {
    let (sa, da) = (src[3], dst[3]);
    if sa <= 0.0 {
        return dst;
    }
    let out_a = sa + da * (1.0 - sa);
    let source = [src[0], src[1], src[2]];
    let blended = if matches!(mode, BlendMode::Normal | BlendMode::Dissolve) || da <= 0.0 {
        source
    } else {
        let b = mix(mode, [dst[0], dst[1], dst[2]], source);
        [0, 1, 2].map(|i| (1.0 - da) * source[i] + da * b[i])
    };
    let mut out = [0.0, 0.0, 0.0, out_a];
    for i in 0..3 {
        out[i] = (sa * blended[i] + da * dst[i] * (1.0 - sa)) / out_a;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(mode: BlendMode, b: f32, s: f32) -> f32 {
        mix(mode, [b; 3], [s; 3])[0]
    }

    #[test]
    fn separable_reference_values() {
        assert!((rgb(BlendMode::Multiply, 0.5, 0.5) - 0.25).abs() < 1e-6);
        assert!((rgb(BlendMode::Screen, 0.5, 0.5) - 0.75).abs() < 1e-6);
        assert!((rgb(BlendMode::Difference, 0.8, 0.3) - 0.5).abs() < 1e-6);
        assert!((rgb(BlendMode::LinearDodge, 0.8, 0.6) - 1.0).abs() < 1e-6);
        assert!((rgb(BlendMode::Overlay, 0.25, 0.5) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn over_respects_alpha() {
        let red = [1.0, 0.0, 0.0, 1.0];
        let half_blue = [0.0, 0.0, 1.0, 0.5];
        let out = over(red, half_blue, BlendMode::Normal);
        assert!((out[0] - 0.5).abs() < 1e-6 && (out[2] - 0.5).abs() < 1e-6);
        assert_eq!(over(red, [0.0; 4], BlendMode::Multiply), red);
        // On an empty backdrop every mode shows the source unchanged.
        let on_empty = over([0.0; 4], half_blue, BlendMode::Multiply);
        assert!((on_empty[2] - 1.0).abs() < 1e-6 && (on_empty[3] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn every_mode_stays_in_range() {
        let steps = [0.0, 0.2, 0.5, 0.8, 1.0];
        for mode in BlendMode::ALL {
            for b in steps {
                for s in steps {
                    let c = mix(mode, [b, s, 0.5], [s, b, 1.0 - b]);
                    assert!(c.iter().all(|v| (-1e-5..=1.00001).contains(v)), "{mode:?}");
                }
            }
        }
    }
}
