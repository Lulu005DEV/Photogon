//! Helpers for the animation tests: a picture of colour layers and a frame
//! for each.

use photogon_core::IRect;
use photogon_core::doc::{Document, Layer, LayerId};

/// A 40 by 30 document with a layer of each colour, all hidden, the first on
/// the bottom. Returns the ids.
pub fn colours(colours: &[[u8; 4]]) -> (Document, Vec<LayerId>) {
    let mut doc = Document::empty(40, 30);
    let mut ids = Vec::new();
    for (i, c) in colours.iter().enumerate() {
        let id = doc.allocate_id();
        let mut layer = Layer::raster(id, format!("Color {}", i + 1));
        layer.write_canvas8(IRect::new(0, 0, 40, 30), &vec![*c; 1200]);
        layer.props.visible = false;
        doc.insert_top(layer);
        ids.push(id);
    }
    (doc, ids)
}

/// One frame for each layer, showing only that layer, with these times.
pub fn animated(colours_in: &[[u8; 4]], delays: &[u32]) -> Document {
    let (mut doc, ids) = colours(colours_in);
    for (n, delay) in delays.iter().enumerate() {
        for (i, id) in ids.iter().enumerate() {
            doc.layer_mut(*id).unwrap().props.visible = i == n;
        }
        doc.add_frame(usize::MAX, *delay).unwrap();
    }
    doc
}

pub const RED: [u8; 4] = [255, 0, 0, 255];
pub const GREEN: [u8; 4] = [0, 255, 0, 255];
pub const BLUE: [u8; 4] = [0, 0, 255, 255];

pub fn visible(doc: &Document, id: LayerId) -> bool {
    doc.layer(id).unwrap().props.visible
}
