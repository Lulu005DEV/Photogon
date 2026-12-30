//! Parts that several of the documents are made of.

use photogon_core::doc::{Anchor, SubPath};
use photogon_core::{Document, IRect, Layer, LayerId};

pub const SIZE: (i32, i32) = (600, 400);

pub fn paper() -> Document {
    let mut doc = Document::new(SIZE.0 as u32, SIZE.1 as u32, Some([255; 4]));
    let rect = doc.canvas();
    let sky: Vec<[u8; 4]> = (0..rect.area() as i32)
        .map(|i| {
            let (x, y) = (i % SIZE.0, i / SIZE.0);
            [(x * 255 / SIZE.0) as u8, (y * 255 / SIZE.1) as u8, 160, 255]
        })
        .collect();
    let id = doc.root()[0];
    if let Some(layer) = doc.layer_mut(id) {
        layer.write_canvas8(rect, &sky);
    }
    doc
}

/// A disc with a soft rim, on a layer of its own.
pub fn disc(doc: &mut Document, name: &str, at: (i32, i32), r: i32, color: [u8; 3]) -> LayerId {
    let mut layer = Layer::raster(doc.allocate_id(), name);
    let rect = IRect::new(at.0 - r, at.1 - r, 2 * r, 2 * r);
    let px: Vec<[u8; 4]> = (0..rect.area() as i32)
        .map(|i| {
            let (x, y) = (i % (2 * r) - r, i / (2 * r) - r);
            let d = ((x * x + y * y) as f32).sqrt();
            let alpha = ((r as f32 - d) * 12.0).clamp(0.0, 255.0) as u8;
            [color[0], color[1], color[2], alpha]
        })
        .collect();
    layer.write_canvas8(rect, &px);
    doc.insert_top(layer)
}

/// A closed outline through these points.
pub fn outline(points: &[(f32, f32)]) -> SubPath {
    SubPath {
        anchors: points.iter().map(|p| Anchor::corner([p.0, p.1])).collect(),
        closed: true,
        ..SubPath::default()
    }
}
