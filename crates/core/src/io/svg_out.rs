//! Writing SVG. Plain shape layers become vector paths. Everything else
//! (pixels, text, masks, effects, blend modes, groups) cannot be written as
//! SVG shapes, so the layers up to and including the topmost such layer are
//! drawn together as one embedded picture, and the shape layers above it
//! stay vectors.

use std::fmt::Write as _;

use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};

use super::IoError;
use super::svg_parts::{base64, shape_element};
use crate::blend::BlendMode;
use crate::composite::flatten;
use crate::doc::{Document, Layer, LayerId, LayerKind, ShapeKind, ShapeSpec, StrokeAlign};
use crate::fill::Fill;

/// The shape a layer holds, if SVG can hold it exactly as it is drawn.
fn plain_shape(layer: &Layer) -> Option<&ShapeSpec> {
    let p = &layer.props;
    let LayerKind::Shape(spec) = &p.kind else {
        return None;
    };
    let solid = spec
        .paint
        .as_ref()
        .is_none_or(|f| matches!(f, Fill::Solid(_)));
    let centred = spec.stroke.is_none_or(|s| s.align == StrokeAlign::Centre) || spec.is_line();
    let simple = !matches!(spec.kind, ShapeKind::Arrow { .. }) && spec.stroke_paint.is_none();
    (p.visible
        && p.blend == BlendMode::Normal
        && layer.mask.is_none()
        && p.vector_mask.is_none()
        && !p.clipped
        && p.artboard.is_none()
        && p.effects.is_empty()
        && p.advanced.is_default()
        && (solid || spec.fill.is_none())
        && centred
        && simple)
        .then_some(spec)
}

/// The picture of the layers `root[..=top]`, as a PNG, or `None` if it is
/// completely empty.
fn base_picture(doc: &Document, above: &[LayerId]) -> Result<Option<Vec<u8>>, IoError> {
    let mut lower = doc.clone();
    for id in above {
        if let Some(layer) = lower.layer_mut(*id) {
            layer.props.visible = false;
        }
    }
    let pixels = flatten(&lower);
    if pixels.iter().all(|p| p[3] == 0) {
        return Ok(None);
    }
    let mut png = Vec::new();
    PngEncoder::new(&mut png).write_image(
        pixels.as_flattened(),
        doc.width,
        doc.height,
        ExtendedColorType::Rgba8,
    )?;
    Ok(Some(png))
}

/// An SVG of `doc`, shown `size` pixels wide and high.
pub fn svg(doc: &Document, size: (u32, u32)) -> Result<(Vec<u8>, Vec<String>), IoError> {
    let root = doc.root();
    let layers: Vec<&Layer> = root.iter().filter_map(|id| doc.layer(*id)).collect();
    // Everything up to the topmost layer that is visible and not a plain
    // shape has to be drawn as a picture.
    let top = layers
        .iter()
        .rposition(|l| l.props.visible && plain_shape(l).is_none());
    let (picture_layers, vector_layers) = match top {
        Some(n) => layers.split_at(n + 1),
        None => (&layers[..0], &layers[..]),
    };
    let above: Vec<LayerId> = vector_layers.iter().map(|l| l.id).collect();
    let png = match top {
        Some(_) => base_picture(doc, &above)?,
        None => None,
    };
    let (w, h) = (doc.width, doc.height);
    let mut out = String::new();
    let _ = write!(
        out,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" \
         xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{}\" height=\"{}\" \
         viewBox=\"0 0 {w} {h}\">\n",
        size.0, size.1
    );
    if let Some(png) = &png {
        let _ = writeln!(
            out,
            "<image x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" \
             xlink:href=\"data:image/png;base64,{}\"/>",
            base64(png)
        );
    }
    let mut vectors = 0;
    for layer in vector_layers {
        if let Some(spec) = plain_shape(layer)
            && let Some(element) = shape_element(layer, spec)
        {
            let _ = writeln!(out, "{element}");
            vectors += 1;
        }
    }
    out.push_str("</svg>\n");

    let drawn = picture_layers.iter().filter(|l| l.props.visible).count();
    let mut notes = Vec::new();
    if drawn > 0 {
        let first = if vectors > 0 {
            format!("{vectors} shape layer(s) above are vectors. ")
        } else {
            String::new()
        };
        notes.push(format!(
            "{first}{drawn} layer(s) at the bottom, up to the topmost one SVG cannot hold as a shape \
             (pixels, text, masks, effects, blend modes, groups, gradients), were drawn as one picture."
        ));
    }
    if vectors == 0 && drawn == 0 {
        notes.push("There was nothing visible to write.".into());
    }
    Ok((out.into_bytes(), notes))
}
