//! The options under Advanced Blending that change what a layer's effects and
//! clipped layers are drawn from.

use super::advanced::{Ctx, blend_layer, with_fill};
use super::content::content;
use super::mix::lerp;
use super::stack::{Buffer, Job, composite};
use crate::doc::{Layer, LayerId, LayerKind};
use crate::fill::Fill;
use crate::space::{Rgb, Space};
use crate::tile::Pixels;
use crate::vector::render_shape_in;

/// For a layer with a mask that hides its effects: the layer without those
/// masks, and one with only them.
pub(super) fn masks_apart(layer: &Layer) -> Option<(Layer, Layer)> {
    let adv = layer.props.advanced;
    let pixel = adv.mask_hides && layer.mask.is_some();
    let vector = adv.vector_mask_hides && layer.props.vector_mask.is_some();
    if !pixel && !vector {
        return None;
    }
    let (mut bare, mut hiding) = (layer.clone(), layer.clone());
    if pixel {
        bare.mask = None;
    } else {
        hiding.mask = None;
    }
    if vector {
        bare.props.vector_mask = None;
    } else {
        hiding.props.vector_mask = None;
    }
    Some((bare, hiding))
}

/// The coverage a layer's effects follow: its transparency under its mask, or
/// only the mask if transparency does not shape the layer.
pub(super) fn shape<S: Space>(job: Job, layer: &Layer) -> Vec<f32> {
    let (doc, rect) = (job.doc, job.rect);
    if layer.props.advanced.transparency_shapes {
        return content::<S>(job, layer).iter().map(|p| p[3]).collect();
    }
    match layer.mask_on(Some(doc.canvas()), rect) {
        Some(mask) => mask.iter().map(|&m| f32::from(m) / 255.0).collect(),
        None => vec![1.0; rect.area()],
    }
}

/// What a stroke around a shape layer follows, when that is not the layer's
/// own coverage: its outline under its mask, though its fill may be partly
/// see-through.
pub(super) fn outline(job: Job, layer: &Layer) -> Option<Vec<f32>> {
    let LayerKind::Shape(spec) = &layer.props.kind else {
        return None;
    };
    let strokes = layer.props.effects.stroke.iter().any(|s| s.enabled);
    let clear = match &spec.paint {
        Some(Fill::Gradient(g)) => g.ramp.table().iter().any(|p| p[3] < 1.0),
        Some(Fill::Pattern(_)) => true,
        _ => false,
    };
    if !strokes || !clear || spec.fill.is_none() {
        return None;
    }
    let mut solid = spec.as_ref().clone();
    (solid.fill, solid.paint) = (Some([255; 4]), None);
    let mut bare = layer.clone();
    bare.pixels = Pixels::from_u8(render_shape_in(&solid, &[]), job.doc.depth);
    bare.props.kind = LayerKind::Raster;
    // Only the coverage counts, so any space will do.
    let own = content::<Rgb>(job, &bare);
    Some(own.iter().map(|p| p[3]).collect())
}

/// Whether the base's effects cover what is clipped to it. They do, even with
/// Blend Clipped Layers as Group off, unless the effects are blended as a
/// group with the base.
pub(super) fn covers_clips(layer: &Layer) -> bool {
    let fx = &layer.props.effects;
    let on = !fx.hidden
        && (fx.color_overlay.iter().any(|o| o.enabled)
            || fx.gradient_overlay.iter().any(|o| o.enabled)
            || fx.pattern_overlay.as_ref().is_some_and(|o| o.enabled)
            || fx.stroke.iter().any(|o| o.enabled));
    on && !layer.props.advanced.interior_group
}

/// Blends a base without effects and then the layers clipped to it, each in
/// its own mode with the picture as the base leaves it. That is worked out as
/// if the base covered every pixel, and then mixed in by how much it does.
pub(super) fn base_and_clips<S: Space>(
    job: Job,
    base: &Layer,
    clipped: &[LayerId],
    (ctx, body): (&Ctx<S>, Buffer<S>),
    acc: &mut [S::Px],
) {
    let (doc, rect) = (job.doc, job.rect);
    let shapes = base.props.advanced.transparency_shapes;
    let mask = base.mask_on(Some(doc.canvas()), rect);
    let masked = |i: usize| mask.as_ref().map_or(1.0, |m| f32::from(m[i]) / 255.0);
    let mut cover: Vec<f32> = body.iter().map(|p| p[3]).collect();
    let mut whole = body;
    for (i, (p, c)) in whole.iter_mut().zip(&mut cover).enumerate() {
        let m = masked(i);
        // The base's transparency limits the clips only if it shapes them.
        p[3] = match (shapes, m > 0.0) {
            (true, _) => 1.0,
            (false, true) => (*c / m).min(1.0),
            (false, false) => 0.0,
        };
        if !shapes {
            *c = m;
        }
    }
    let ctx = Ctx::<S> {
        opacity: 1.0,
        mode: ctx.mode,
        adv: ctx.adv,
        target: None,
        letters: None,
        soft: None,
    }
    .without_knockout()
    .unshaped(&whole, None);
    let full = with_fill(&mut whole, ctx.adv.fill);
    let mut with = acc.to_vec();
    blend_layer::<S>(&mut with, &whole, &full, rect, &ctx);
    composite::<S>(job, clipped, &mut with);
    for ((a, b), c) in acc.iter_mut().zip(with).zip(&cover) {
        *a = lerp(*a, b, c * base.props.opacity);
    }
}

/// Draws clipped layers over the picture one by one, each in its own mode,
/// inside the base's shape.
pub(super) fn clip_apart<S: Space>(job: Job, base: &Layer, clipped: &[LayerId], acc: &mut [S::Px]) {
    let cover = content::<S>(job, base);
    for &id in clipped {
        let mut with = acc.to_vec();
        composite::<S>(job, &[id], &mut with);
        for ((a, b), c) in acc.iter_mut().zip(with).zip(&cover) {
            *a = lerp(*a, b, c[3] * base.props.opacity);
        }
    }
}
