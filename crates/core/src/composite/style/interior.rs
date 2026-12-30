//! A styled layer's own pixels and the effects inside its shape.

use super::Scene;
use super::effect::{Effect, in_place_of};
use super::inside;
use crate::blend::{BlendMode, weakens};
use crate::composite::advanced::{Ctx, blend_layer, keep_untouched, tested};
use crate::composite::mix::lerp;
use crate::composite::stack::Buffer;
use crate::doc::Knockout;
use crate::space::{Own, Space};

/// Blends the layer and what lies inside it. As a group, the effects recolor
/// the pixels first and the result blends as the layer does; otherwise each
/// effect goes over the blended layer in its own mode.
pub(super) fn blend<S: Space>(
    scene: &Scene,
    inner: &[Effect],
    mut body: Buffer<S>,
    stack: (&Ctx<S>, &mut [S::Px]),
) {
    let (ctx, acc) = stack;
    let (cover, fill) = (scene.cover(), ctx.adv.fill);
    if !ctx.adv.interior_group && ctx.mode != BlendMode::Dissolve {
        return apart::<S>((inner, scene.own), &cover, &body, ctx, acc);
    }
    let keep = inside::apply::<S>(scene.own, inner, &cover, &mut body);
    let coverage: Vec<f32> = body.iter().map(|p| p[3]).collect();
    for (p, k) in body.iter_mut().zip(&keep) {
        // As a group the fill opacity takes the effects with it.
        let kept = if ctx.adv.interior_group { 0.0 } else { 1.0 - k };
        p[3] *= fill + (1.0 - fill) * kept;
    }
    blend_layer::<S>(acc, &body, &coverage, scene.rect, ctx);
}

/// Every pixel is worked out as if the layer covered it whole, then mixed in
/// by how much it does. That way an edge shows no fringe of the color below
/// an effect.
fn apart<S: Space>(
    (inner, colors): (&[Effect], &Own),
    cover: &[f32],
    body: &[S::Px],
    ctx: &Ctx<S>,
    acc: &mut [S::Px],
) {
    let adv = &ctx.adv;
    let colors: Vec<(Buffer<S>, &Effect)> =
        inner.iter().map(|e| (e.colors::<S>(colors), e)).collect();
    for (i, dst) in acc.iter_mut().enumerate() {
        let c = cover[i];
        if c <= 0.0 {
            continue;
        }
        let (before, mut own) = (*dst, body[i]);
        let under = (before[3] > 0.0).then(|| tested::<S>(before));
        let weight = adv.blend_if.weight(tested::<S>(own), under) * ctx.opacity;
        let start = match adv.knockout {
            Knockout::None => before,
            _ => ctx.target.map_or(S::Px::default(), |t| t[i]),
        };
        let solid = (own[3] / c).min(1.0);
        own[3] = solid * adv.fill;
        // Transparency that does not shape the layer counts as fill, too.
        let fill = match !adv.transparency_shapes && weakens(ctx.mode) {
            true => solid * adv.fill,
            false => adv.fill,
        };
        let mut x = S::over(start, own, ctx.mode, fill);
        let mut ground = None;
        for (px, effect) in &colors {
            let mut e = px[i];
            e[3] = (e[3] / c).min(1.0) * effect.strength;
            let below = *ground.get_or_insert(x);
            if !effect.apart {
                ground = None;
            }
            if e[3] <= 0.0 {
                continue;
            }
            x = if effect.apart {
                in_place_of::<S>(x, below, e, effect.mode)
            } else {
                S::over(x, e, effect.mode, effect.fill(e[3]))
            };
        }
        *dst = lerp(before, x, c * weight);
        keep_untouched::<S>(adv, dst, before);
    }
}
