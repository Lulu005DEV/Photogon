//! CMYK pictures to try things on, with their gray and RGB twins.

#![allow(dead_code)]

use photogon_core::mode::ColorMode;
use photogon_core::tile::InkPx;
use photogon_core::{Depth, Document, IRect, Layer, LayerId};

pub const W: i32 = 64;
pub const H: i32 = 48;

pub fn all() -> IRect {
    IRect::new(0, 0, W, H)
}

/// Inks that differ in all four channels, partly see-through.
pub fn inks(i: i32) -> InkPx {
    let (x, y) = (i % W, i / W);
    let v = |a: i32| (a.rem_euclid(256)) as f32 / 255.0;
    let alpha = if x > 50 { v(x * 4) } else { 1.0 };
    [v(x * 4), v(y * 5), v(x * y), alpha, v(x * 3 + y * 2)]
}

/// A CMYK picture, and one RGB and one gray picture with the same numbers.
pub fn three(depth: Depth) -> [Document; 3] {
    [ColorMode::Cmyk, ColorMode::Rgb, ColorMode::Rgb].map(|mode| {
        let mut doc = Document::empty(W as u32, H as u32);
        (doc.depth, doc.info.mode) = (depth, mode);
        doc
    })
}

pub fn filled(depth: Depth) -> [Document; 3] {
    let px: Vec<InkPx> = (0..W * H).map(inks).collect();
    let [mut cmyk, mut rgb, mut gray] = three(depth);
    for (n, doc) in [&mut cmyk, &mut rgb, &mut gray].into_iter().enumerate() {
        let mut layer = Layer::raster(doc.allocate_id(), "Ink");
        layer.pixels = photogon_core::Pixels::new(doc.store());
        let px: Vec<InkPx> = match n {
            2 => px.iter().map(|p| [p[4], p[4], p[4], p[3], 1.0]).collect(),
            _ => px.clone(),
        };
        layer.write_whole(all(), &px);
        doc.insert_top(layer);
    }
    [cmyk, rgb, gray]
}

pub fn id(doc: &Document) -> LayerId {
    doc.active.unwrap()
}
