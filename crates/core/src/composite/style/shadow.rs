//! Drop shadows and inner shadows.

use super::Scene;
use super::effect::{Effect, Paint};
use super::field::{angle, contoured, grain, shifted, softened, throw};
use crate::doc::{MAX_EFFECT, Shadow};

/// Spreads and softens `field`, and moves it along the light.
fn thrown(scene: &Scene, s: &Shadow, field: &[f32]) -> Vec<f32> {
    let soft = softened(field, scene.w(), scene.h(), s.size, s.spread);
    let at = angle(s.angle, s.global_light, scene.light);
    let by = throw(at, s.distance.clamp(0.0, MAX_EFFECT));
    shifted(&soft, scene.w(), by)
}

fn finish(scene: &Scene, s: &Shadow, mut wide: Vec<f32>, inside: bool) -> Effect {
    contoured(&mut wide, scene.w(), &s.contour, s.anti_alias);
    let mut field = scene.crop(&wide);
    grain(&mut field, s.noise, scene.rect);
    if inside {
        for (f, c) in field.iter_mut().zip(scene.cover()) {
            *f *= c;
        }
    }
    Effect::new(field, Paint::Solid(s.color), s.opacity, s.blend)
}

/// A shadow cast behind the layer.
pub(super) fn drop(scene: &Scene, s: &Shadow) -> Effect {
    finish(scene, s, thrown(scene, s, scene.shape), false)
}

/// A shadow cast inside the layer by whatever lies outside its edge.
pub(super) fn inner(scene: &Scene, s: &Shadow) -> Effect {
    let outside: Vec<f32> = scene.shape.iter().map(|a| 1.0 - a).collect();
    finish(scene, s, thrown(scene, s, &outside), true)
}
