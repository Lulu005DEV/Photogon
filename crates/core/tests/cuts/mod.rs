//! Things in one color, ways to choose them, and what is left of them after.
#![allow(dead_code, clippy::unwrap_used)]

use photogon_core::doc::LayerId;
use photogon_core::paint::fill::FloodSettings;
use photogon_core::segment::{Image, RegionSettings, exact_object, grow_region};
use photogon_core::select::{self, Coverage, SelectOp};
use photogon_core::{Depth, Document, IRect};

pub const RED: [u8; 3] = [101, 11, 11];
pub const W: i32 = 400;
pub const H: i32 = 300;

pub fn all() -> IRect {
    IRect::new(0, 0, W, H)
}

/// How much of each pixel lies in a disc, or in a box.
pub fn cover(inside: impl Fn(f32, f32) -> bool) -> Vec<f32> {
    let one = |i: i32| {
        let (x, y) = ((i % W) as f32, (i / W) as f32);
        let hit = |s: &i32| {
            let (u, v) = ((s % 8) as f32, (s / 8) as f32);
            inside(x + (u + 0.5) / 8.0, y + (v + 0.5) / 8.0)
        };
        (0..64).filter(hit).count() as f32 / 64.0
    };
    (0..W * H).map(one).collect()
}

pub fn disc() -> Vec<f32> {
    cover(|x, y| (x - 120.0).hypot(y - 130.0) < 60.0)
}

pub fn boxy() -> Vec<f32> {
    cover(|x, y| (60.0..190.0).contains(&x) && (80.0..160.0).contains(&y))
}

/// The shape in red on `paper`, which may be nothing.
pub fn painted(shape: &[f32], paper: Option<[u8; 3]>, depth: Depth) -> (Document, LayerId) {
    let mut doc = Document::new(W as u32, H as u32, paper.map(|p| [p[0], p[1], p[2], 255]));
    doc.set_depth(depth);
    let id = doc.active.unwrap();
    let mix = |a: &f32| match paper {
        Some(p) => {
            let one = |c: usize| f32::from(RED[c]) * a + f32::from(p[c]) * (1.0 - a);
            [one(0) / 255.0, one(1) / 255.0, one(2) / 255.0, 1.0]
        }
        None => {
            let [r, g, b] = RED.map(|v| f32::from(v) / 255.0);
            [r, g, b, *a]
        }
    };
    let px: Vec<_> = shape.iter().map(mix).collect();
    doc.layer_mut(id).unwrap().write_canvas(all(), &px);
    if paper.is_some() {
        assert!(doc.background_from_layer(id));
    }
    (doc, id)
}

pub fn wand(doc: &mut Document, seed: (i32, i32)) {
    let settings = FloodSettings {
        smooth: true,
        ..FloodSettings::default()
    };
    assert!(select::wand(doc, seed, settings, SelectOp::Replace, 0.0));
}

/// Chooses the shape as Object Selection does, from a map on a coarse grid.
pub fn object(doc: &mut Document, shape: &[f32], cell: usize) {
    let (w, h) = (W as usize, H as usize);
    let mean = |x: usize, y: usize| {
        let (x, y) = (x / cell * cell, y / cell * cell);
        let ys = y..(y + cell).min(h);
        let all: Vec<f32> = ys
            .flat_map(|v| (x..(x + cell).min(w)).map(move |u| shape[v * w + u]))
            .collect();
        all.iter().sum::<f32>() / all.len() as f32
    };
    let map: Vec<f32> = (0..w * h).map(|i| mean(i % w, i / w)).collect();
    let image = Image::from_doc(doc, all());
    let data = exact_object(&image, &map, cell as f32);
    let data = data.iter().map(|v| (v * 255.0).round() as u8).collect();
    select::apply(doc, Coverage { rect: all(), data }, SelectOp::Replace, 0.0);
}

/// The most that any pixel differs from `color`, outside of `but`.
pub fn stain(doc: &Document, id: LayerId, color: [u8; 4], but: Option<IRect>) -> u8 {
    let px = doc.layer(id).unwrap().read_canvas8(all());
    let kept = |i: i32| but.is_none_or(|r| !r.contains(i % W, i / W));
    (0..W * H)
        .filter(|i| kept(*i))
        .map(|i| {
            let p = px[i as usize];
            match color[3] {
                0 => p[3],
                _ => (0..4).map(|c| p[c].abs_diff(color[c])).max().unwrap(),
            }
        })
        .max()
        .unwrap()
}

pub type Choose = fn(&mut Document, &[f32]);

/// Chooses the shape as Quick Selection does, with a stroke inside it.
pub fn quick(doc: &mut Document) {
    let image = Image::from_doc(doc, all());
    let stroke = [(95.0, 120.0), (145.0, 120.0)];
    let data = grow_region(&image, &stroke, RegionSettings::default());
    select::apply(doc, Coverage { rect: all(), data }, SelectOp::Replace, 0.0);
}

pub fn ways() -> [(&'static str, Choose); 3] {
    [
        ("wand", |doc, _| wand(doc, (120, 120))),
        ("object", |doc, shape| object(doc, shape, 5)),
        ("quick", |doc, _| quick(doc)),
    ]
}
