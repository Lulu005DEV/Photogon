//! The two operations: Apply Image changes a layer, Calculations make a channel.

use super::{Component, Operand, Source, bright, place};
use crate::blend::{BlendMode, mix};
use crate::doc::{Document, LayerKind};
use crate::paint::selection_weights;
use crate::tile::{InkPx, Plane};

/// Which colour channels of the layer Apply Image changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Whole,
    /// One channel, by its place.
    One(u8),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ApplyImage {
    pub source: Operand,
    pub blend: BlendMode,
    /// 0 to 1.
    pub opacity: f32,
    pub target: Target,
}

/// Blends the source into the active layer, limited to the selection. The
/// layer's own transparency is kept. `false` if there is nothing to do.
pub fn apply_image(doc: &mut Document, params: &ApplyImage) -> bool {
    let canvas = doc.canvas();
    let Some(id) = doc.active else {
        return false;
    };
    let Some(layer) = doc.layer(id) else {
        return false;
    };
    if !matches!(layer.props.kind, LayerKind::Raster) || layer.props.locks.pixels {
        return false;
    }
    if params.source.source == Source::Layer(id) && params.target != Target::Whole {
        return false;
    }
    let Some(source) = params.source.read(doc, canvas) else {
        return false;
    };
    let weights = selection_weights(doc, canvas);
    let (mode, lay) = (doc.info.mode.clone(), doc.lay_whole());
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    let mut out = layer.read_whole(canvas);
    let mode = &mode;
    for ((d, s), w) in out.iter_mut().zip(&source).zip(&weights) {
        let amount = params.opacity.clamp(0.0, 1.0) * f32::from(*w) / 255.0;
        let whole = params.source.component == Component::Whole;
        let alpha = if whole { s[3] } else { 1.0 };
        let solid = |p: &InkPx| [p[0], p[1], p[2], 1.0, p[4]];
        match params.target {
            Target::Whole => {
                let blended = lay(solid(d), solid(s), params.blend, 1.0);
                for c in [0, 1, 2, 4] {
                    d[c] += (blended[c] - d[c]) * amount * alpha;
                }
            }
            Target::One(i) => {
                let c = place(i);
                let v = if whole { bright(mode, *s) } else { s[0] };
                let blended = mix(params.blend, [d[c]; 3], [v; 3])[0];
                d[c] += (blended - d[c]) * amount * alpha;
            }
        }
    }
    layer.write_whole(canvas, &out);
    true
}

/// Two channels combined: the second is blended over the first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calculation {
    pub a: Operand,
    pub b: Operand,
    pub blend: BlendMode,
    pub opacity: f32,
}

/// The result as a gray plane, or `None` if a source is gone.
pub fn calculate(doc: &Document, calc: &Calculation) -> Option<Plane<u8>> {
    let canvas = doc.canvas();
    let (a, b) = (calc.a.read(doc, canvas)?, calc.b.read(doc, canvas)?);
    // One channel comes as a gray, whatever the picture's mode.
    let gray = |o: &Operand, p: &InkPx| match o.component {
        Component::Whole if !matches!(o.source, Source::Channel(_)) => bright(&doc.info.mode, *p),
        _ => p[0],
    };
    let data: Vec<u8> = a
        .iter()
        .zip(&b)
        .map(|(a, b)| {
            let (x, y) = (gray(&calc.a, a), gray(&calc.b, b));
            let blended = mix(calc.blend, [x; 3], [y; 3])[0];
            let v = x + (blended - x) * calc.opacity.clamp(0.0, 1.0);
            (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
        })
        .collect();
    let mut plane = Plane::from_rect(canvas, &data, 0);
    plane.prune();
    Some(plane)
}
