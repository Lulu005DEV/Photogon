//! Channel histograms for the Levels and Curves editors.

use crate::composite;
use crate::depth::Px;
use crate::doc::{Document, Layer, LayerId};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::space::{Cmyk, Lab, Rgb, Space};

/// Pixel counts per value: combined brightness, then the color values (red,
/// green and blue, or what the picture has instead), then the black of CMYK
/// pictures.
pub type Histogram = Box<[[u32; 256]; 5]>;

/// Counts the visible pixels of a layer, or of the whole composite.
pub fn histogram(doc: &Document, id: Option<LayerId>) -> Histogram {
    let canvas = doc.canvas();
    let layer = id.and_then(|id| doc.layer(id));
    match doc.info.mode {
        ColorMode::Cmyk => counted::<Cmyk>(&match layer {
            Some(layer) => own_pixels::<Cmyk>(layer, canvas),
            None => composite::render_inks(doc, canvas),
        }),
        ColorMode::Lab => counted::<Lab>(&layer_or_all(doc, layer)),
        // Light is counted by how it looks.
        _ => counted::<Rgb>(&doc.own().shown(layer_or_all(doc, layer))),
    }
}

fn own_pixels<S: Space>(layer: &Layer, canvas: IRect) -> Vec<S::Px> {
    let (dx, dy) = layer.props.offset;
    S::read(&layer.pixels, canvas.translate(-dx, -dy))
}

fn layer_or_all(doc: &Document, layer: Option<&Layer>) -> Vec<Px> {
    match layer {
        Some(layer) => layer.read_canvas(doc.canvas()),
        None => composite::render(doc, doc.canvas()),
    }
}

fn counted<S: Space>(pixels: &[S::Px]) -> Histogram {
    let mut out: Histogram = Box::new([[0; 256]; 5]);
    // Large images are sampled; the shape of the graph is what matters.
    let step = (pixels.len() / 2_000_000).max(1);
    let bin = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as usize;
    for p in pixels.iter().step_by(step).filter(|p| p[3] > 0.0) {
        out[0][bin(S::gray(*p))] += 1;
        for (n, &i) in S::COLORS.iter().enumerate() {
            out[n + 1][bin(p[i])] += 1;
        }
    }
    out
}
