//! Outer glow and inner glow.

use super::Scene;
use super::edge::signed_distance;
use super::effect::{Effect, Paint};
use super::field::{contoured, grain, softened};
use crate::doc::{Glow, GlowSource, GlowTechnique, MAX_EFFECT};

/// How strong a glow spreading from `edge` (1 where it is solid) is, out to
/// `size` pixels away. A narrow range reaches full strength closer to it.
fn spread_out(scene: &Scene, g: &Glow, edge: &[f32]) -> Vec<f32> {
    let (w, h) = (scene.w(), scene.h());
    let gain = 100.0 / g.range.clamp(1.0, 100.0);
    let mut field = if g.technique == GlowTechnique::Precise {
        let size = g.size.clamp(0.0, MAX_EFFECT);
        let grown = (size * g.spread.clamp(0.0, 100.0) / 100.0).round();
        // From the middle of a pixel to that of the first solid one.
        signed_distance(edge, w, h)
            .iter()
            .map(|d| d + 0.5)
            .map(|d| (1.0 - (d - grown).max(0.0) / (size - grown + 1.0)).clamp(0.0, 1.0) * 0.5)
            .collect()
    } else {
        softened(edge, w, h, g.size, g.spread)
    };
    for v in &mut field {
        *v = (*v * gain).min(1.0);
    }
    field
}

/// The glow of a field over the working area, as an effect.
fn finish(scene: &Scene, g: &Glow, mut wide: Vec<f32>, inside: bool) -> Effect {
    contoured(&mut wide, scene.w(), &g.contour, g.anti_alias);
    let mut field = scene.crop(&wide);
    if inside && g.source == GlowSource::Center {
        field.iter_mut().for_each(|v| *v = 1.0 - *v);
    }
    let paint = match &g.gradient {
        None => Paint::Solid(g.color),
        Some(gradient) => {
            // Its first color is next to the edge.
            let along = field.iter().map(|v| 1.0 - v).collect();
            if inside {
                field.fill(1.0);
            } else {
                // The colors fade out only where the glow is faint.
                let range = (g.range / 100.0).clamp(0.01, 1.0);
                let whole = 1.0 / (range * range);
                field.iter_mut().for_each(|v| *v = (*v * whole).min(1.0));
            }
            Paint::Table(Box::new(gradient.clone()), along)
        }
    };
    grain(&mut field, g.noise, scene.rect);
    if inside {
        let cover = scene.cover();
        field.iter_mut().zip(cover).for_each(|(f, c)| *f *= c);
    }
    Effect::new(field, paint, g.opacity, g.blend)
}

/// A glow around the outside of the layer.
pub(super) fn outer(scene: &Scene, g: &Glow) -> Effect {
    finish(scene, g, spread_out(scene, g, scene.shape), false)
}

/// A glow inside the layer, from its edge or from its middle.
pub(super) fn inner(scene: &Scene, g: &Glow) -> Effect {
    let outside: Vec<f32> = scene.shape.iter().map(|a| 1.0 - a).collect();
    finish(scene, g, spread_out(scene, g, &outside), true)
}
