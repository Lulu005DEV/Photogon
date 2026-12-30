//! Strokes: a line traced around the layer's shape.

use super::Scene;
use super::edge::{band, signed_distance};
use super::effect::{Effect, Paint};
use crate::blend::BlendMode;
use crate::doc::{MAX_EFFECT, Outline, StrokeFill, StrokePosition};

/// What the line is painted with, over the rectangle being drawn.
fn paint(scene: &Scene, line: &Outline) -> Paint {
    let patterns = &scene.doc.extras.patterns;
    match &line.fill {
        StrokeFill::Color => Paint::Solid(line.color),
        StrokeFill::Gradient(g) => {
            // Laid out in the box round the stroke, not round the layer.
            let beyond = match line.position {
                StrokePosition::Outside => line.size,
                StrokePosition::Inside => 0.0,
                StrokePosition::Center => line.size / 2.0,
            };
            let around = scene.bounds.inflate(beyond.max(0.0).ceil() as i32);
            Paint::Gradient(Box::new(g.clone()), scene.rect, around)
        }
        StrokeFill::Pattern(p) => Paint::Each(p.render(patterns, scene.rect, scene.bounds)),
    }
}

/// The stroke beside the layer (its outer part) and over it (its inner part).
/// `open` is how much shows through the layer of what lies behind it.
pub(super) fn effects(
    scene: &Scene,
    line: &Outline,
    open: &[f32],
) -> (Option<Effect>, Option<Effect>) {
    let size = line.size.clamp(0.0, MAX_EFFECT);
    if size <= 0.0 {
        return (None, None);
    }
    let (low, high) = match line.position {
        StrokePosition::Outside => (0.0, size),
        StrokePosition::Inside => (-size, 0.0),
        StrokePosition::Center => (-size / 2.0, size / 2.0),
    };
    let distance = scene.crop(&signed_distance(scene.traced, scene.w(), scene.h()));
    let cover = scene.cover();
    let (mut beside, mut over) = (Vec::new(), Vec::new());
    for ((d, c), open) in distance.iter().zip(&cover).zip(open) {
        let whole = band(*d, low, high);
        let (within, beyond) = (band(*d, low, 0.0), band(*d, 0.0, high));
        let share = match line.position {
            StrokePosition::Outside => 0.0,
            StrokePosition::Inside => 1.0,
            StrokePosition::Center => within / (within + beyond).max(1e-6),
        };
        let own = (whole * share).min(*c);
        over.push(own);
        // The layer goes over this part and takes some of it away again.
        let rest = (whole - own).min(1.0 - c);
        beside.push((rest / open.max(1e-3)).min(1.0));
    }
    let strokes = &scene.layer.props.effects.stroke;
    let several = strokes.iter().filter(|s| s.enabled).count() > 1;
    let make = |field: Vec<f32>| {
        let used = field.iter().any(|v| *v > 0.0);
        used.then(|| Effect {
            apart: several && line.blend != BlendMode::Dissolve,
            ..Effect::new(field, paint(scene, line), line.opacity, line.blend)
        })
    };
    (make(beside), make(over))
}
