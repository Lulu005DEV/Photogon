//! Blending a layer into the stack with fill opacity, Blend If, knockout and
//! per-channel blending.

use super::mix::{blend_into, lerp, noise, over};
use crate::blend::{BlendMode, weakens};
use crate::doc::{Advanced, Knockout, Layer};
use crate::geom::IRect;
use crate::space::{Letters, Pixel, Space};

/// How one layer is blended.
pub(super) struct Ctx<'a, S: Space> {
    pub opacity: f32,
    pub mode: BlendMode,
    pub adv: Advanced,
    /// What a knockout cuts down to: the stack as it was when the enclosing
    /// group began (shallow) or the Background (deep). `None` is
    /// transparency.
    pub target: Option<&'a [S::Px]>,
    /// Type is mixed in a way of its own.
    pub letters: Option<Letters>,
    /// How solid the layer itself is at each pixel, where that weakens its
    /// color as Fill does: with Transparency Shapes Layer off, in the modes
    /// where Fill does so.
    pub soft: Option<Vec<f32>>,
}

impl<'a, S: Space> Ctx<'a, S> {
    pub fn of(layer: &Layer, mode: BlendMode, start: Option<&'a [S::Px]>) -> Self {
        let adv = layer.props.advanced;
        let target = (adv.knockout != Knockout::None).then_some(start).flatten();
        Self {
            opacity: layer.props.opacity,
            mode,
            adv,
            target,
            letters: Letters::of(layer),
            soft: None,
        }
    }

    /// The same for the pixels of a layer whose transparency does not shape
    /// it: `body` has them under their mask, and `mask` is that alone.
    pub fn unshaped(mut self, body: &[S::Px], mask: Option<&[u8]>) -> Self {
        if !self.adv.transparency_shapes && weakens(self.mode) {
            let part = |i: usize| mask.map_or(1.0, |m| f32::from(m[i]) / 255.0);
            let own = |(i, p): (usize, &S::Px)| (p[3] / part(i).max(1e-6)).min(1.0);
            self.soft = Some(body.iter().enumerate().map(own).collect());
        }
        self
    }

    /// The same layer with knockout switched off, for layers clipped to a base.
    pub fn without_knockout(mut self) -> Self {
        self.adv.knockout = Knockout::None;
        self.target = None;
        self
    }
}

/// Applies the fill opacity to `pixels` and returns each pixel's coverage
/// from before it (what a knockout cuts by).
pub(super) fn with_fill<P: Pixel>(pixels: &mut [P], fill: f32) -> Vec<f32> {
    let cover = pixels.iter().map(|p| p[3]).collect();
    if fill < 1.0 {
        for p in pixels.iter_mut() {
            p[3] *= fill;
        }
    }
    cover
}

/// Blends `src` (fill opacity already in its alpha) into `acc`. `cover` is the
/// coverage of the layer's shape, before the fill opacity.
pub(super) fn blend_layer<S: Space>(
    acc: &mut [S::Px],
    src: &[S::Px],
    cover: &[f32],
    rect: IRect,
    ctx: &Ctx<S>,
) {
    let adv = &ctx.adv;
    let own = |i: usize| ctx.soft.as_ref().map_or(1.0, |s| s[i]);
    let way = |i: usize| (ctx.mode, adv.fill * own(i), ctx.letters);
    let plain = adv.blend_if.is_default() && adv.knockout == Knockout::None && adv.touches_all();
    if plain && ctx.soft.is_none() {
        let way = way(0);
        return blend_into::<S>(acc, src, rect, ctx.opacity, way);
    }
    let w = rect.w.max(1) as usize;
    for (i, dst) in acc.iter_mut().enumerate() {
        let mut s = src[i];
        let under = (dst[3] > 0.0).then(|| tested::<S>(*dst));
        let weight = adv.blend_if.weight(tested::<S>(s), under) * ctx.opacity;
        let knock = cover[i] * weight;
        // A knockout is worked out as if the layer covered the pixel whole,
        // and then mixed in by how much it does.
        s[3] *= match adv.knockout {
            Knockout::None => weight,
            _ => 1.0 / cover[i].max(1e-6),
        };
        if ctx.mode == BlendMode::Dissolve {
            let (x, y) = (rect.x + (i % w) as i32, rect.y + (i / w) as i32);
            s[3] = if noise(x, y) < s[3] { 1.0 } else { 0.0 };
        }
        let before = *dst;
        *dst = if adv.knockout == Knockout::None {
            over::<S>(before, s, way(i))
        } else {
            let base = ctx.target.map_or(S::Px::default(), |t| t[i]);
            lerp(before, over::<S>(base, s, way(i)), knock)
        };
        keep_untouched::<S>(adv, dst, before);
    }
}

/// Puts back the channels that the layer leaves alone.
pub(super) fn keep_untouched<S: Space>(adv: &Advanced, dst: &mut S::Px, before: S::Px) {
    for (n, &c) in S::COLORS.iter().enumerate() {
        if !adv.touches(n) {
            dst[c] = before[c];
        }
    }
}

/// What Blend If looks at: brightness, then each color value.
pub(super) fn tested<S: Space>(p: S::Px) -> [f32; 5] {
    let mut out = [S::gray(p), 0.0, 0.0, 0.0, 1.0];
    for (n, &c) in S::COLORS.iter().enumerate() {
        out[n + 1] = p[c];
    }
    out
}
