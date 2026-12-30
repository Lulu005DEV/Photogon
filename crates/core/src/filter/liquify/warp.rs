//! Drawing a mesh: a small preview and the full-size layer.

use rayon::prelude::*;

use super::Mesh;
use crate::doc::{Document, LayerId};
use crate::filter::apply::{Plan, apply_planned};
use crate::filter::{Image, fx::util::bilinear};
use crate::geom::IRect;
use crate::io::{IoError, write_atomic};
use crate::transform::premultiply;

/// Warps premultiplied pixels. `origin` is the canvas position of the first
/// pixel and `scale` how many canvas pixels one of these stands for.
/// With `loose`, nothing comes in from beyond the edges of the picture.
pub fn warp_pixels(
    image: &Image,
    mesh: &Mesh,
    origin: (f32, f32),
    scale: f32,
    loose: bool,
) -> Vec<[f32; 4]> {
    let row = |y: usize| {
        (0..image.width).map(move |x| {
            let (cx, cy) = (
                origin.0 + (x as f32 + 0.5) * scale,
                origin.1 + (y as f32 + 0.5) * scale,
            );
            let d = mesh.at(cx, cy);
            let p = bilinear(image, x as f32 + d[0] / scale, y as f32 + d[1] / scale);
            let there = if loose {
                mesh.within(cx + d[0], cy + d[1])
            } else {
                1.0
            };
            p.map(|v| v * there)
        })
    };
    (0..image.height)
        .into_par_iter()
        .flat_map_iter(row)
        .collect()
}

/// A reduced copy of one layer, as it looks, to draw strokes on.
pub struct Preview {
    pub image: Image,
    /// Canvas pixels per preview pixel.
    pub factor: usize,
}

impl Preview {
    pub fn new(doc: &Document, id: LayerId, longest: usize) -> Option<Self> {
        let canvas = doc.canvas();
        let pixels = doc.layer_shown(doc.layer(id)?, canvas);
        let (w, h) = (canvas.w as usize, canvas.h as usize);
        let factor = w.max(h).div_ceil(longest.max(1)).max(1);
        let (pw, ph) = (w.div_ceil(factor), h.div_ceil(factor));
        let mut data = vec![[0.0f32; 4]; pw * ph];
        for (py, row) in data.chunks_mut(pw).enumerate() {
            for (px, out) in row.iter_mut().enumerate() {
                let (mut sum, mut n) = ([0.0f32; 4], 0.0);
                for y in (py * factor)..((py + 1) * factor).min(h) {
                    for x in (px * factor)..((px + 1) * factor).min(w) {
                        let p = premultiply(pixels[y * w + x]);
                        sum.iter_mut().zip(p).for_each(|(s, v)| *s += v);
                        n += 1.0;
                    }
                }
                *out = sum.map(|s| s / f32::max(n, 1.0));
            }
        }
        let rect = IRect::new(0, 0, pw as i32, ph as i32);
        Some(Self {
            image: Image {
                rect,
                width: pw,
                height: ph,
                open: false,
                data,
            },
            factor,
        })
    }

    pub fn render(&self, mesh: &Mesh) -> Vec<[f32; 4]> {
        warp_pixels(&self.image, mesh, (0.0, 0.0), self.factor as f32, true)
    }
}

/// Writes a mesh to a file of its own.
pub fn save(path: &std::path::Path, mesh: &Mesh) -> Result<(), IoError> {
    let text = serde_json::to_string(mesh).map_err(|e| IoError::Unsupported(e.to_string()))?;
    write_atomic(path, text.as_bytes())
}

pub fn load(path: &std::path::Path) -> Result<Mesh, IoError> {
    let text = std::fs::read_to_string(path)?;
    let mesh: Option<Mesh> = serde_json::from_str(&text).ok();
    mesh.filter(Mesh::is_sound)
        .ok_or_else(|| IoError::Unsupported("this is not a mesh that Photogon saved".into()))
}

/// Applies the mesh to a layer, inside the selection.
pub fn apply(doc: &mut Document, id: LayerId, mesh: &Mesh) -> bool {
    if mesh.is_identity() || !mesh.is_sound() {
        return false;
    }
    // A Background has no clear pixels: its edges are drawn out instead.
    let loose = doc.layer(id).is_some_and(|l| !l.props.background);
    let plan = Plan {
        reach: mesh.reach(),
        fills: false,
        spreads: true,
        only: None,
    };
    doc.on_sheets(|doc| {
        apply_planned(doc, id, plan, |image, _, _| {
            let origin = (image.rect.x as f32, image.rect.y as f32);
            warp_pixels(image, mesh, origin, 1.0, loose)
        })
    })
}
