//! Layer styles: draws a layer together with its effects.
//!
//! Effects fall in three groups. Those behind the layer (drop shadows, outer
//! glow, the outside of a bevel and of strokes) are blended into the stack one
//! by one. Those inside it (overlays, satin, inner glow, inner shadows, the
//! inside of a bevel, and of strokes last) recolour the layer's own pixels
//! before it is blended.

mod bevel;
mod edge;
mod effect;
mod field;
mod glow;
mod inside;
mod interior;
mod relief;
mod shadow;
mod stroke;
mod tent;

use super::advanced::Ctx;
use super::mix::blend_into;
use super::stack::Buffer;
use crate::blend::weakens;
use crate::doc::{Document, Layer, Light};
use crate::geom::IRect;
use crate::space::{Own, Space};
use effect::{Effect, in_place_of};

/// What an effect needs to know about the layer it decorates.
pub(super) struct Scene<'a> {
    pub doc: &'a Document,
    pub own: &'a Own,
    pub layer: &'a Layer,
    /// The layer's coverage (alpha after its mask) over `wide`.
    pub shape: &'a [f32],
    /// What strokes are traced around: the same, except that a shape layer is
    /// traced around its outline however it is filled.
    pub traced: &'a [f32],
    /// The rectangle being drawn, grown so blurs have context at its edges.
    pub wide: IRect,
    pub rect: IRect,
    /// Where gradients and patterns are laid out: the layer's own bounds.
    pub bounds: IRect,
    pub light: Light,
}

impl Scene<'_> {
    pub fn w(&self) -> usize {
        self.wide.w as usize
    }

    pub fn h(&self) -> usize {
        self.wide.h as usize
    }

    /// The part of a `wide` field that covers `rect`.
    pub fn crop(&self, field: &[f32]) -> Vec<f32> {
        field::crop(field, self.wide, self.rect)
    }

    /// The layer's coverage over `rect`.
    pub fn cover(&self) -> Vec<f32> {
        self.crop(self.shape)
    }
}

/// Draws the layer `body` (already masked and clipped) with its effects.
pub(super) fn draw<S: Space>(scene: &Scene, body: Buffer<S>, stack: (&Ctx<S>, &mut [S::Px])) {
    let (ctx, acc) = stack;
    let (rect, fx) = (scene.rect, &scene.layer.props.effects);
    let cover = scene.cover();
    let paint = ctx.adv.fill * ctx.opacity;
    let kept = left_behind(&cover, paint);
    let open: Vec<f32> = cover.iter().map(|c| 1.0 - c * paint).collect();
    // What lies behind the layer, each with whether the layer knocks it out.
    let mut behind: Vec<(Effect, bool)> = Vec::new();
    let lines: Vec<_> = fx.stroke.iter().filter(|s| s.enabled).collect();
    let strokes: Vec<_> = lines
        .iter()
        .rev()
        .map(|l| stroke::effects(scene, l, &open))
        .collect();
    let shadows = fx.drop_shadow.iter().rev().filter(|s| s.enabled);
    behind.extend(shadows.map(|s| {
        let mut shadow = shadow::drop(scene, s);
        if s.knocked_out {
            // The strokes beside the layer knock it out as well.
            for line in strokes.iter().filter_map(|s| s.0.as_ref()) {
                let under = shadow.field.iter_mut().zip(&line.field);
                under.for_each(|(v, l)| *v *= 1.0 - l);
            }
        }
        (shadow, s.knocked_out)
    }));
    let glows = fx.outer_glow.iter().filter(|g| g.enabled);
    behind.extend(glows.map(|g| (glow::outer(scene, g), true)));
    let lit = fx.bevel.as_ref().filter(|b| b.enabled);
    let slope = lit.map(|b| bevel::effects(scene, b));
    behind.extend(
        slope
            .iter()
            .flat_map(|s| s.outside.iter().cloned().map(|e| (e, true))),
    );
    // A stroke's outer part lies beside the layer, so nothing is knocked out.
    behind.extend(
        strokes
            .iter()
            .filter_map(|s| s.0.clone().map(|e| (e, false))),
    );
    let mut ground: Option<Buffer<S>> = None;
    for (e, knock) in behind {
        let layer = if knock {
            e.kept(&kept).colors::<S>(scene.own)
        } else {
            e.colors::<S>(scene.own)
        };
        if e.apart {
            let ground = ground.get_or_insert_with(|| acc.to_vec());
            for ((now, below), px) in acc.iter_mut().zip(ground).zip(layer) {
                let mut px = px;
                px[3] *= e.strength * ctx.opacity;
                *now = in_place_of::<S>(*now, *below, px, e.mode);
            }
            continue;
        }
        laid::<S>(acc, &layer, rect, &e, ctx.opacity);
    }

    let mut inner = inside::list(scene, &cover);
    let mut over = Vec::new();
    if let Some(slope) = slope {
        inner.extend(slope.inside);
        over = slope.over;
    }
    inner.extend(strokes.into_iter().filter_map(|s| s.1));
    interior::blend::<S>(scene, &inner, body, (ctx, &mut *acc));

    for e in &over {
        laid::<S>(acc, &e.colors::<S>(scene.own), rect, e, ctx.opacity);
    }
}

/// Lays an effect, given as `colors`, on what is there.
fn laid<S: Space>(acc: &mut [S::Px], colors: &[S::Px], rect: IRect, e: &Effect, opacity: f32) {
    if !weakens(e.mode) {
        let strength = e.strength * opacity;
        return blend_into::<S>(acc, colors, rect, strength, (e.mode, 1.0, None));
    }
    for (dst, color) in acc.iter_mut().zip(colors) {
        let mut color = *color;
        color[3] *= e.strength * opacity;
        if color[3] > 0.0 {
            *dst = S::over(*dst, color, e.mode, color[3]);
        }
    }
}

/// The share of an effect behind the layer that is left where the layer
/// knocks it out. The layer covers it by `cover` times `paint` (its fill and
/// opacity) anyway; what may show through in the end is `1 - cover`.
fn left_behind(cover: &[f32], paint: f32) -> Vec<f32> {
    cover
        .iter()
        .map(|c| {
            let open = 1.0 - c * paint;
            if open > 1e-6 {
                ((1.0 - c) / open).min(1.0)
            } else {
                0.0
            }
        })
        .collect()
}
