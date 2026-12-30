//! Layer > Matting: cleaning the edges of a cut-out. Defringe gives the edge
//! the colour of the picture just inside it; the matte commands take out the
//! black or white the edge was once mixed with.

use super::{Document, LayerId, LayerKind};
use crate::color::Rgba8;
use crate::depth::Px;
use crate::paint::can_paint;

/// The widest fringe Defringe looks at, in pixels.
pub const MAX_FRINGE: u32 = 200;

impl Document {
    fn matte_target(&self, id: LayerId) -> bool {
        can_paint(self, id)
            && self
                .layer(id)
                .is_some_and(|l| matches!(l.props.kind, LayerKind::Raster) && !l.props.background)
    }

    /// Replaces the colour of every pixel within `width` of the layer's edge
    /// with that of the nearest pixel further in. Coverage does not change.
    pub fn defringe(&mut self, id: LayerId, width: u32) -> bool {
        let area = self.layer(id).map(|l| l.pixel_bounds());
        let Some(area) = area.filter(|a| !a.is_empty() && self.matte_target(id)) else {
            return false;
        };
        self.on_sheets(|doc| {
            let Some(layer) = doc.layer_mut(id) else {
                return false;
            };
            let mut pixels = layer.read_canvas(area);
            let (w, h) = (area.w as usize, area.h as usize);
            let deep = depths(&pixels, w, h, width);
            spread(&mut pixels, &deep, w, h, width);
            layer.write_canvas(area, &pixels);
            true
        })
    }

    /// Gives soft edges the color of what lies inside them. `amount` is 0 to 1.
    pub fn decontaminate(&mut self, id: LayerId, amount: f32) -> bool {
        if !self.matte_target(id) {
            return false;
        }
        self.on_sheets(|doc| {
            let canvas = doc.canvas();
            let Some(layer) = doc.layer_mut(id) else {
                return false;
            };
            let area = layer.pixels.alpha_bounds();
            let mut px = layer.pixels.read_rect(area);
            let (dx, dy) = layer.props.offset;
            let mask = layer.mask_on(Some(canvas), area.translate(dx, dy));
            let cover: Vec<u8> = px
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let shown = mask.as_ref().map_or(255.0, |m| f32::from(m[i]));
                    (p[3] * shown).round() as u8
                })
                .collect();
            // Edges are half clear; inside, the color is sure.
            let solid = |p: &Px| [p[0], p[1], p[2], 1.0];
            let mut colors: Vec<Px> = px.iter().map(solid).collect();
            let (w, h) = (area.w as usize, area.h as usize);
            crate::segment::decontaminate(&mut colors, &cover, w, h, amount);
            for (p, c) in px.iter_mut().zip(colors) {
                p[..3].copy_from_slice(&c[..3]);
            }
            layer.pixels.write_rect(area, &px);
            true
        })
    }

    /// Takes `matte` (black or white) out of the half-transparent pixels.
    pub fn remove_matte(&mut self, id: LayerId, matte: Rgba8) -> bool {
        if !self.matte_target(id) {
            return false;
        }
        self.on_sheets(|doc| {
            let m = doc.own().color(matte);
            let Some(layer) = doc.layer_mut(id) else {
                return false;
            };
            let area = layer.pixels.alpha_bounds();
            layer.pixels.update_rect(area, |_, _, p| {
                let a = p[3];
                if a <= 0.0 || a >= 1.0 {
                    return p;
                }
                let c = |i: usize| ((p[i] - m[i] * (1.0 - a)) / a).clamp(0.0, 1.0);
                [c(0), c(1), c(2), a]
            });
            true
        })
    }
}

fn neighbours(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    let left = (x > 0).then(|| i - 1);
    let right = (x + 1 < w).then_some(i + 1);
    let up = (y > 0).then(|| i - w);
    let down = (y + 1 < h).then_some(i + w);
    [left, right, up, down].into_iter().flatten()
}

/// How many steps each pixel is from the edge, up to `width` + 1. Pixels that
/// are not fully opaque are at 0. The sides of the area count as transparent.
fn depths(pixels: &[Px], w: usize, h: usize, width: u32) -> Vec<u32> {
    let inside = width + 1;
    let mut deep = vec![inside; pixels.len()];
    let mut front = Vec::new();
    for (i, p) in pixels.iter().enumerate() {
        if p[3] < 1.0 {
            deep[i] = 0;
            front.push(i);
        }
    }
    let rim = |i: usize| {
        let (x, y) = (i % w, i / w);
        x == 0 || x == w - 1 || y == 0 || y == h - 1
    };
    let mut next: Vec<usize> = (0..pixels.len())
        .filter(|&i| deep[i] > 1 && rim(i))
        .collect();
    for step in 1..=width {
        next.extend(front.iter().flat_map(|&i| neighbours(i, w, h)));
        next.retain(|&i| deep[i] > step);
        next.sort_unstable();
        next.dedup();
        next.iter().for_each(|&i| deep[i] = step);
        front = std::mem::take(&mut next);
    }
    deep
}

/// Carries the colours of the inside out over the fringe, one step at a time.
/// Without any inside (a thin line) the most opaque pixels stand in for it.
fn spread(pixels: &mut [Px], deep: &[u32], w: usize, h: usize, width: u32) {
    let deepest = deep.iter().copied().max().unwrap_or(0).min(width + 1);
    if deepest == 0 {
        return;
    }
    let mut done: Vec<bool> = deep.iter().map(|&d| d == deepest).collect();
    let mut front: Vec<usize> = (0..done.len()).filter(|&i| done[i]).collect();
    // Half-transparent pixels can lie a little further out than the edge.
    for _ in 0..width + 64 {
        let mut next: Vec<(usize, [f32; 3])> = Vec::new();
        for &i in &front {
            for n in neighbours(i, w, h) {
                if done[n] || pixels[n][3] <= 0.0 {
                    continue;
                }
                done[n] = true;
                let near: Vec<Px> = neighbours(n, w, h)
                    .filter(|k| front.binary_search(k).is_ok())
                    .map(|k| pixels[k])
                    .collect();
                let count = near.len().max(1) as f32;
                let mean = |c: usize| near.iter().map(|p| p[c]).sum::<f32>() / count;
                next.push((n, [mean(0), mean(1), mean(2)]));
            }
        }
        if next.is_empty() {
            return;
        }
        for (i, c) in &next {
            pixels[*i][..3].copy_from_slice(c);
        }
        front = next.into_iter().map(|n| n.0).collect();
        front.sort_unstable();
    }
}
