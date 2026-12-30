//! Shared scenes for the layer style tests.

#![allow(dead_code, clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::composite::render_display;
use photogon_core::doc::*;
use photogon_core::{Document, IRect, Layer};

pub const RED: [u8; 4] = [220, 40, 30, 255];
pub const WHITE: [u8; 4] = [255; 4];
pub const GREEN: [u8; 4] = [0, 255, 0, 255];

/// A red 30 pixel square at (35, 35) on white, with `fx` on it.
pub fn styled(fx: LayerEffects) -> Document {
    let mut doc = Document::new(100, 100, Some(WHITE));
    let mut layer = Layer::raster(doc.allocate_id(), "Square");
    let rect = IRect::new(35, 35, 30, 30);
    layer.write_canvas8(rect, &vec![RED; rect.area()]);
    layer.props.effects = fx;
    doc.insert_top(layer);
    doc
}

pub fn at(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    render_display(doc, IRect::new(x, y, 1, 1))[0]
}

pub fn light(p: [u8; 4]) -> i32 {
    p[..3].iter().map(|&v| i32::from(v)).sum()
}

pub fn plain() -> Document {
    styled(LayerEffects::default())
}

pub fn normal_shadow() -> Shadow {
    Shadow {
        blend: BlendMode::Normal,
        ..Shadow::default()
    }
}
