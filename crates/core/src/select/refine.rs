//! Smooth, Border, Grow and Similar.

use std::collections::HashMap;

use super::{Coverage, SelectOp, apply, bounds};
use crate::composite::render_look;
use crate::depth::Px;
use crate::doc::Document;
use crate::filter::{blur, distance};
use crate::paint::flood::matches;

fn current(doc: &Document, margin: i32) -> Option<Coverage> {
    let rect = bounds(doc)?.inflate(margin).intersect(doc.canvas());
    let data = doc.selection.as_ref()?.read_rect(rect);
    Some(Coverage { rect, data })
}

/// Rounds off corners and fills small gaps: blur by `radius`, then sharpen
/// the edge back to about a pixel.
pub fn smooth(doc: &mut Document, radius: u32) -> bool {
    let Some(shape) = current(doc, radius as i32 + 2) else {
        return false;
    };
    let (w, h) = (shape.rect.w as usize, shape.rect.h as usize);
    let mut data: Vec<f32> = shape.data.iter().map(|&v| f32::from(v)).collect();
    blur::gaussian(&mut data, w, h, radius as f32 * 0.6 + 0.5);
    let out = data
        .iter()
        .map(|v| (((v - 127.5) * 3.0) + 127.5).clamp(0.0, 255.0) as u8)
        .collect();
    let rect = shape.rect;
    apply(doc, Coverage { rect, data: out }, SelectOp::Replace, 0.0);
    true
}

/// Keeps a band `width` pixels wide centred on the selection edge.
pub fn border(doc: &mut Document, width: u32) -> bool {
    let half = width as f32 / 2.0;
    let Some(shape) = current(doc, half.ceil() as i32 + 2) else {
        return false;
    };
    let (w, h) = (shape.rect.w as usize, shape.rect.h as usize);
    let inside: Vec<bool> = shape.data.iter().map(|&v| v >= 128).collect();
    let outside: Vec<bool> = inside.iter().map(|&v| !v).collect();
    let to_inside = distance::distance_to(&inside, w, h);
    let to_outside = distance::distance_to(&outside, w, h);
    let data = inside
        .iter()
        .zip(to_inside.iter().zip(&to_outside))
        .map(|(&is_in, (&di, &do_))| {
            // Signed distance from the edge, positive inside.
            let s = if is_in { do_ - 0.5 } else { 0.5 - di };
            ((half + 0.5 - s.abs()).clamp(0.0, 1.0) * 255.0) as u8
        })
        .collect();
    let rect = shape.rect;
    apply(doc, Coverage { rect, data }, SelectOp::Replace, 0.0);
    true
}

fn source(doc: &Document, all_layers: bool) -> Option<Vec<Px>> {
    let canvas = doc.canvas();
    if all_layers {
        Some(render_look(doc, canvas))
    } else {
        Some(doc.layer_shown(doc.active_layer()?, canvas))
    }
}

/// Grow: adds the pixels touching the selection whose colour is within
/// `tolerance` of a selected neighbour. One ring per call.
pub fn grow_by_colour(doc: &mut Document, tolerance: u8, all_layers: bool) -> bool {
    let Some(pixels) = source(doc, all_layers) else {
        return false;
    };
    let Some(shape) = current(doc, 1) else {
        return false;
    };
    let canvas = doc.canvas();
    let width = canvas.w as usize;
    let rect = shape.rect;
    let mut data = shape.data.clone();
    for y in rect.y..rect.bottom() {
        for x in rect.x..rect.right() {
            let i = (y - rect.y) as usize * rect.w as usize + (x - rect.x) as usize;
            if shape.data[i] >= 128 {
                continue;
            }
            let here = pixels[y as usize * width + x as usize];
            let near = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
            let joins = near.filter(|&d| d != (0, 0)).any(|(dx, dy)| {
                shape.at(x + dx, y + dy) >= 128 && {
                    let n = pixels[(y + dy) as usize * width + (x + dx) as usize];
                    matches(here, n, tolerance)
                }
            });
            if joins {
                data[i] = 255;
            }
        }
    }
    apply(doc, Coverage { rect, data }, SelectOp::Replace, 0.0);
    true
}

fn cell(p: Px, size: f32) -> [i32; 3] {
    [0, 1, 2].map(|c| (p[c] * 255.0 / size).floor() as i32)
}

/// Similar: selects every pixel in the image within `tolerance` of a colour
/// that is already selected. Selected colours are grouped into cells of the
/// tolerance's size, one sample per cell, so it is approximate.
pub fn select_similar(doc: &mut Document, tolerance: u8, all_layers: bool) -> bool {
    let (Some(pixels), Some(shape)) = (source(doc, all_layers), current(doc, 0)) else {
        return false;
    };
    let size = f32::from(tolerance.max(2));
    let canvas = doc.canvas();
    let width = canvas.w as usize;
    let mut samples: HashMap<[i32; 3], Px> = HashMap::new();
    for y in shape.rect.y..shape.rect.bottom() {
        for x in shape.rect.x..shape.rect.right() {
            if shape.at(x, y) >= 128 {
                let p = pixels[y as usize * width + x as usize];
                samples.entry(cell(p, size)).or_insert(p);
            }
        }
    }
    let data = pixels
        .iter()
        .map(|&p| {
            let [r, g, b] = cell(p, size);
            let mut hit = false;
            for (dr, dg, db) in neighbours() {
                hit |= samples
                    .get(&[r + dr, g + dg, b + db])
                    .is_some_and(|&s| matches(p, s, tolerance));
            }
            if hit { 255 } else { 0 }
        })
        .collect();
    apply(doc, Coverage { rect: canvas, data }, SelectOp::Replace, 0.0);
    true
}

fn neighbours() -> impl Iterator<Item = (i32, i32, i32)> {
    (-1..=1).flat_map(|a| (-1..=1).flat_map(move |b| (-1..=1).map(move |c| (a, b, c))))
}
