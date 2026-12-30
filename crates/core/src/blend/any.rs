//! The same as `over` and `over_filled` for pixels of any number of color
//! values, mixed by a rule that is handed in. RGB pictures do not come here.

use super::BlendMode;
use super::fill::neutral;

/// A pixel taken apart into its color values and its coverage.
pub trait Parts<const N: usize>: Copy {
    fn color(self) -> [f32; N];
    fn of(color: [f32; N], alpha: f32) -> Self;
    fn alpha(self) -> f32;
}

impl Parts<3> for [f32; 4] {
    fn color(self) -> [f32; 3] {
        [self[0], self[1], self[2]]
    }
    fn of([a, b, c]: [f32; 3], alpha: f32) -> Self {
        [a, b, c, alpha]
    }
    fn alpha(self) -> f32 {
        self[3]
    }
}

impl Parts<4> for [f32; 5] {
    fn color(self) -> [f32; 4] {
        [self[0], self[1], self[2], self[4]]
    }
    fn of([c, m, y, k]: [f32; 4], alpha: f32) -> Self {
        [c, m, y, alpha, k]
    }
    fn alpha(self) -> f32 {
        self[3]
    }
}

/// The blended color where the layer's fill opacity `f` is between 0 and 1.
fn weakened<const N: usize>(
    mode: BlendMode,
    f: f32,
    b: [f32; N],
    s: [f32; N],
    mix: impl Fn(BlendMode, [f32; N], [f32; N]) -> [f32; N],
) -> [f32; N] {
    if mode == BlendMode::HardMix {
        return std::array::from_fn(|i| {
            let hit = ((b[i] - f * (1.0 - s[i])) / (1.0 - f)).clamp(0.0, 1.0);
            b[i] + (hit - b[i]) / f
        });
    }
    let Some(still) = neutral(mode) else {
        return mix(mode, b, s);
    };
    let hit = mix(mode, b, s.map(|v| still + f * (v - still)));
    std::array::from_fn(|i| b[i] + (hit[i] - b[i]) / f)
}

/// Composites straight-alpha `src` over `dst`. `src`'s coverage already
/// includes `fill`, the layer's fill opacity.
pub fn over_filled_by<const N: usize, P: Parts<N>>(
    dst: P,
    src: P,
    mode: BlendMode,
    fill: f32,
    mix: impl Fn(BlendMode, [f32; N], [f32; N]) -> [f32; N],
) -> P {
    let (sa, da) = (src.alpha(), dst.alpha());
    if sa <= 0.0 {
        return dst;
    }
    let out_a = sa + da * (1.0 - sa);
    let (below, source) = (dst.color(), src.color());
    let blended = if matches!(mode, BlendMode::Normal | BlendMode::Dissolve) || da <= 0.0 {
        source
    } else {
        let b = if fill > 0.0 && fill < 1.0 {
            weakened(mode, fill, below, source, mix)
        } else {
            mix(mode, below, source)
        };
        std::array::from_fn(|i| (1.0 - da) * source[i] + da * b[i])
    };
    let out = std::array::from_fn(|i| (sa * blended[i] + da * below[i] * (1.0 - sa)) / out_a);
    P::of(out, out_a)
}

#[cfg(test)]
mod tests {
    use super::super::{mix, over_filled};
    use super::*;

    #[test]
    fn with_the_rgb_rule_it_is_the_rgb_way() {
        let (dst, src) = ([0.2, 0.6, 0.9, 0.7], [0.8, 0.3, 0.1, 0.4]);
        for mode in BlendMode::ALL {
            for fill in [1.0, 0.4] {
                let (a, b) = (
                    over_filled(dst, src, mode, fill),
                    over_filled_by(dst, src, mode, fill, mix),
                );
                let near = a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
                assert!(near, "{mode:?} {fill}: {a:?} {b:?}");
            }
        }
    }
}
