//! Effects that recolour the layer's own pixels.

use super::effect::{Effect, Paint};
use super::field::{angle, contoured, shifted, softened_by, throw};
use super::{Scene, glow, shadow};
use crate::doc::{MAX_EFFECT, Satin};
use crate::space::{Own, Space};

/// Silky bands from two copies of the shape pulled apart along the light.
fn satin(scene: &Scene, s: &Satin, cover: &[f32]) -> Effect {
    let (w, h) = (scene.w(), scene.h());
    let at = angle(s.angle, s.global_light, scene.light);
    // At no distance they are still a pixel apart to each side.
    let (dx, dy) = throw(at, s.distance.clamp(1.0, MAX_EFFECT));
    let mut soft = scene.shape.to_vec();
    softened_by(&mut soft, (w, h), s.size.clamp(0.0, MAX_EFFECT));
    // Each copy has gone through the contour before they are compared.
    contoured(&mut soft, w, &s.contour, s.anti_alias);
    let (near, far) = (shifted(&soft, w, (dx, dy)), shifted(&soft, w, (-dx, -dy)));
    let bands: Vec<f32> = near.iter().zip(&far).map(|(a, b)| (a - b).abs()).collect();
    let mut field = scene.crop(&bands);
    for (f, c) in field.iter_mut().zip(cover) {
        *f = if s.invert { 1.0 - *f } else { *f } * c;
    }
    Effect::new(field, Paint::Solid(s.color), s.opacity, s.blend)
}

/// Every effect that recolours the layer, bottom first (apart from the
/// bevel). Where an effect has several copies the first listed ends on top.
pub(super) fn list(scene: &Scene, cover: &[f32]) -> Vec<Effect> {
    let fx = &scene.layer.props.effects;
    let (doc, rect, bounds) = (scene.doc, scene.rect, scene.bounds);
    let mut out = Vec::new();
    for o in fx.color_overlay.iter().rev().filter(|o| o.enabled) {
        out.push(Effect::new(
            cover.to_vec(),
            Paint::Solid(o.color),
            o.opacity,
            o.blend,
        ));
    }
    for o in fx.gradient_overlay.iter().rev().filter(|o| o.enabled) {
        let paint = Paint::Gradient(Box::new(o.gradient.clone()), rect, bounds);
        out.push(Effect::new(cover.to_vec(), paint, o.opacity, o.blend));
    }
    for o in fx.pattern_overlay.iter().filter(|o| o.enabled) {
        let paint = Paint::Each(o.pattern.render(&doc.extras.patterns, rect, bounds));
        out.push(Effect::new(cover.to_vec(), paint, o.opacity, o.blend));
    }
    out.extend(
        fx.satin
            .iter()
            .filter(|s| s.enabled)
            .map(|s| satin(scene, s, cover)),
    );
    out.extend(
        fx.inner_glow
            .iter()
            .filter(|g| g.enabled)
            .map(|g| glow::inner(scene, g)),
    );
    for s in fx.inner_shadow.iter().rev().filter(|s| s.enabled) {
        out.push(shadow::inner(scene, s));
    }
    out
}

/// Paints the effects onto `body` and returns, per pixel, how much of the
/// layer's shape they left uncovered (1.0 for none).
pub(super) fn apply<S: Space>(
    own: &Own,
    effects: &[Effect],
    cover: &[f32],
    body: &mut [S::Px],
) -> Vec<f32> {
    let mut keep = vec![1.0; body.len()];
    let mut ground = None;
    for e in effects {
        if e.apart && ground.is_none() {
            ground = Some(body.to_vec());
        }
        let below = ground.as_deref().filter(|_| e.apart);
        e.paint_into::<S>(own, cover, body, (&mut keep, below));
    }
    keep
}
