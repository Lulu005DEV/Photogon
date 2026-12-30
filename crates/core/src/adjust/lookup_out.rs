//! The adjustment layers of a picture as one color table (File > Export >
//! Color Lookup Table), for programs that read `.cube` files.

use std::fmt::Write as _;

use crate::composite::render;
use crate::depth::Depth;
use crate::doc::{Document, Layer, LayerId, LayerKind};
use crate::geom::IRect;

/// What `cube` found to put into the table.
pub struct CubeFile {
    pub text: String,
    /// Layers that look at more than one pixel's own color, or only at a part
    /// of the picture; the table can't hold that.
    pub left_out: Vec<String>,
}

/// Whether there is an adjustment layer that is switched on.
pub fn has_adjustments(doc: &Document) -> bool {
    shown(doc).next().is_some()
}

fn shown(doc: &Document) -> impl Iterator<Item = LayerId> + '_ {
    let adjusts = |l: &&Layer| matches!(l.props.kind, LayerKind::Adjustment(_));
    let ids = doc.layers().filter(adjusts).map(|l| l.id);
    ids.filter(|&id| doc.is_shown(id))
}

/// A table with `side` steps for red, green and blue. `None` without an
/// adjustment layer that is on.
pub fn cube(doc: &Document, side: usize, title: &str) -> Option<CubeFile> {
    let mut order: Vec<LayerId> = shown(doc).collect();
    if order.is_empty() {
        return None;
    }
    order = doc.stacked(&order);
    let (w, h) = ((side * side) as u32, side as u32);
    let mut grid = Document::new(w, h, None);
    grid.info = doc.info.clone();
    grid.set_depth(match doc.depth {
        Depth::Float => Depth::Float,
        _ => Depth::Sixteen,
    });
    let area = IRect::new(0, 0, w as i32, h as i32);
    let step = |v: usize| v as f32 / (side - 1) as f32;
    let colors: Vec<[f32; 4]> = (0..side * side * side)
        .map(|i| {
            let (x, green) = (i % (side * side), i / (side * side));
            [step(x % side), step(green), step(x / side), 1.0]
        })
        .collect();
    if let Some(bottom) = grid.active_layer_mut() {
        bottom.pixels.write_rect(area, &colors);
    }
    let mut left_out = Vec::new();
    for layer in order.iter().filter_map(|&id| doc.layer(id)) {
        let around = match &layer.props.kind {
            LayerKind::Adjustment(a) => a.reach() > 0,
            _ => true,
        };
        if around || layer.mask.is_some() && !is_open(layer, doc) || layer.props.clipped {
            left_out.push(layer.props.name.clone());
            continue;
        }
        let mut copy = layer.clone();
        copy.id = grid.allocate_id();
        (copy.mask, copy.props.vector_mask) = (None, None);
        grid.insert_top(copy);
    }
    let made = render(&grid, area);
    let mut text = format!(
        "TITLE \"{}\"\nLUT_3D_SIZE {side}\n",
        title.replace('"', "'")
    );
    // Red changes fastest, then green, then blue.
    for i in 0..side * side * side {
        let (red, green, blue) = (i % side, i / side % side, i / (side * side));
        let p = made[green * side * side + blue * side + red];
        let c = |v: f32| if v.is_finite() { v } else { 0.0 };
        let _ = writeln!(text, "{:.6} {:.6} {:.6}", c(p[0]), c(p[1]), c(p[2]));
    }
    Some(CubeFile { text, left_out })
}

/// A mask that hides nothing.
fn is_open(layer: &Layer, doc: &Document) -> bool {
    let cover = layer.mask_on(Some(doc.canvas()), doc.canvas());
    cover.is_none_or(|c| c.iter().all(|v| *v == 255))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::adjust::{Adjustment, Lookup, LookupKind, lookup};
    use crate::color::WHITE;
    use crate::composite::render_display;

    fn with(doc: &mut Document, a: Adjustment) {
        let kind = LayerKind::Adjustment(Box::new(a));
        let id = doc.allocate_id();
        doc.insert_top(Layer::new(id, "Change", kind));
    }

    #[test]
    fn a_table_does_what_the_layers_do() {
        let mut doc = Document::new(640, 400, Some(WHITE));
        assert!(cube(&doc, 9, "none").is_none());
        let id = doc.active.unwrap();
        let area = doc.canvas();
        let layer = doc.layer_mut(id).unwrap();
        layer.pixels.update_rect(area, |x, y, _| {
            [x as f32 / 640.0, y as f32 / 400.0, 0.4, 1.0]
        });
        let plain = doc.clone();
        with(
            &mut doc,
            Adjustment::BrightnessContrast {
                brightness: 30,
                contrast: 25,
                legacy: false,
            },
        );
        with(&mut doc, Adjustment::Invert);
        let file = cube(&doc, 33, "Look").unwrap();
        assert!(file.left_out.is_empty() && file.text.starts_with("TITLE \"Look\""));
        lookup::parse(LookupKind::Cube, &file.text).unwrap();
        let mut other = plain;
        let table = Lookup::new("a.cube", LookupKind::Cube, file.text);
        with(&mut other, Adjustment::ColorLookup(table));
        let (a, b) = (render_display(&doc, area), render_display(&other, area));
        let worst = a
            .iter()
            .zip(&b)
            .flat_map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c])));
        assert!(worst.max().unwrap() <= 2);
    }
}
