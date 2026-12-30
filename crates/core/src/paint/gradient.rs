//! Gradients of any number of colour stops.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::{blend_pixel, can_paint, selection_weights};
use crate::blend::BlendMode;
use crate::color::Rgba8;
use crate::depth::Depth;
use crate::doc::{Document, LayerId};
use crate::fill::ColorRamp;
use crate::space::Rgb as Four;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GradientShape {
    #[default]
    Linear,
    Radial,
    Angle,
    Reflected,
    Diamond,
}

impl GradientShape {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Linear, "Linear"),
        (Self::Radial, "Radial"),
        (Self::Angle, "Angle"),
        (Self::Reflected, "Reflected"),
        (Self::Diamond, "Diamond"),
    ];

    /// Position along the gradient (0..1) of point `p` for a drag `a` to `b`.
    pub fn position(self, a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        let (px, py) = (p.0 - a.0, p.1 - a.1);
        let along = (px * dx + py * dy) / len2;
        let across = (py * dx - px * dy) / len2;
        let t = match self {
            Self::Linear => along,
            Self::Radial => (px.hypot(py)) / len2.sqrt(),
            Self::Angle => {
                (py.atan2(px) - dy.atan2(dx)).rem_euclid(std::f32::consts::TAU)
                    / std::f32::consts::TAU
            }
            Self::Reflected => along.abs(),
            Self::Diamond => along.abs() + across.abs(),
        };
        t.clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub shape: GradientShape,
    pub ramp: ColorRamp,
    pub opacity: f32,
    /// A little noise to hide banding. Only 8-bit pictures can show banding.
    pub dither: bool,
    pub blend: BlendMode,
}

impl Gradient {
    /// Two colours, normal blending, dithered.
    pub fn two(shape: GradientShape, from: Rgba8, to: Rgba8, opacity: f32) -> Self {
        Self {
            shape,
            ramp: ColorRamp::two(from, to),
            opacity,
            dither: true,
            blend: BlendMode::Normal,
        }
    }
}

/// Draws the gradient dragged from `a` to `b` over the layer.
pub fn apply(
    doc: &mut Document,
    layer: LayerId,
    gradient: &Gradient,
    a: (f32, f32),
    b: (f32, f32),
) -> bool {
    if !can_paint(doc, layer) {
        return false;
    }
    doc.on_sheets(|doc| draw(doc, layer, gradient, a, b))
}

fn draw(
    doc: &mut Document,
    layer: LayerId,
    gradient: &Gradient,
    a: (f32, f32),
    b: (f32, f32),
) -> bool {
    let (own, lay) = (doc.own(), doc.lay());
    // Mixed as red, green and blue it is worked out for every pixel.
    let table = (!own.is_plain()).then(|| gradient.ramp.table_own::<Four>(&own));
    let color = |t: f32| match &table {
        Some(table) => table[(t * (table.len() - 1) as f32).round() as usize],
        None => gradient.ramp.at(t),
    };
    let canvas = doc.canvas();
    let weights = selection_weights(doc, canvas);
    let Some(target) = doc.layer_mut(layer) else {
        return false;
    };
    let mut pixels = target.read_canvas(canvas);
    let w = canvas.w as usize;
    let dither = if gradient.dither && target.pixels.depth() == Depth::Eight {
        1.0 / 255.0
    } else {
        0.0
    };
    pixels
        .par_chunks_mut(w)
        .zip(weights.par_chunks(w))
        .enumerate()
        .for_each(|(y, (row, weight))| {
            for (x, px) in row.iter_mut().enumerate() {
                if weight[x] == 0 {
                    continue;
                }
                let t = gradient
                    .shape
                    .position(a, b, (x as f32 + 0.5, y as f32 + 0.5));
                let c = color(t);
                let noise = (((x * 7 + y * 13) % 16) as f32 / 16.0 - 0.47) * dither;
                let src = [c[0] + noise, c[1] + noise, c[2] + noise, c[3]];
                let amount = f32::from(weight[x]) / 255.0 * gradient.opacity;
                *px = if gradient.blend == BlendMode::Normal {
                    blend_pixel(*px, src, amount)
                } else {
                    lay(
                        *px,
                        [src[0], src[1], src[2], src[3] * amount],
                        gradient.blend,
                    )
                };
            }
        });
    target.write_painted(canvas, &pixels);
    true
}
