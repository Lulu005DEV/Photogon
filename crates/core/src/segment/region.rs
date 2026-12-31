//! Edge-aware region growing from a brush stroke: Quick Selection and the
//! Selection Brush. It learns the colour under the stroke and spreads to
//! neighbours that match it, without stepping across a strong edge. Of that
//! `stroke_cut` keeps the thing the stroke is on.

use crate::geom::beside;
use std::collections::VecDeque;

use super::color_model::Model;
use super::exact::exact_edge;
use super::image::Image;
use super::stroke_cut::under_stroke;
use crate::filter::blur;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionSettings {
    /// Brush radius in pixels.
    pub radius: f32,
    /// Largest colour distance under the brush from the colours in its middle
    /// (0..1), by half. What the region spreads to has to be closer.
    pub tolerance: f32,
    /// Largest colour change between two touching pixels (0..1). Below this
    /// the region may follow a gradient; above it, it stops.
    pub edge: f32,
    /// Keep the result inside the brush instead of spreading (Selection Brush).
    pub brush_only: bool,
}

impl Default for RegionSettings {
    fn default() -> Self {
        Self {
            radius: 12.0,
            tolerance: 0.2,
            edge: 0.12,
            brush_only: false,
        }
    }
}

/// How many colors are told apart under the stroke.
const COLORS: usize = 5;
/// The region spreads to what is this much closer to one of them than the
/// tolerance asks for: with several of them there is no need to go far.
const CLOSE: f32 = 0.2;

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() / 3f32.sqrt()
}

/// Pixels within `radius` of the stroke (points are dabbed every pixel).
fn footprint(w: usize, h: usize, stroke: &[(f32, f32)], radius: f32) -> Vec<bool> {
    let mut out = vec![false; w * h];
    let mut dab = |cx: f32, cy: f32| {
        let (x0, x1) = (
            (cx - radius).floor().max(0.0) as usize,
            (cx + radius).ceil() as usize,
        );
        let (y0, y1) = (
            (cy - radius).floor().max(0.0) as usize,
            (cy + radius).ceil() as usize,
        );
        for y in y0..=y1.min(h.saturating_sub(1)) {
            for x in x0..=x1.min(w.saturating_sub(1)) {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                if dx * dx + dy * dy <= radius * radius {
                    out[y * w + x] = true;
                }
            }
        }
    };
    for pair in stroke.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let steps = ((b.0 - a.0).hypot(b.1 - a.1).ceil() as usize).max(1);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            dab(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        }
    }
    if let [only] = stroke {
        dab(only.0, only.1);
    }
    out
}

/// A mask (0..=255, image-sized) of the region the stroke picks out.
pub fn grow_region(image: &Image, stroke: &[(f32, f32)], settings: RegionSettings) -> Vec<u8> {
    let (w, h) = (image.w, image.h);
    let mut out = vec![0u8; w * h];
    if w == 0 || h == 0 || stroke.is_empty() {
        return out;
    }
    let seeds = footprint(w, h, stroke, settings.radius);
    let core = footprint(w, h, stroke, (settings.radius * 0.4).max(1.5));
    let under = image.px.iter().zip(&core).filter(|(_, c)| **c);
    let under: Vec<[f32; 3]> = under.map(|(p, _)| *p).collect();
    if under.is_empty() {
        return out;
    }
    let colors = Model::fit(&under, COLORS).centers();
    let off = |p: [f32; 3]| {
        let each = colors.iter().map(|c| distance(p, *c));
        each.fold(f32::MAX, f32::min)
    };
    let mut inside = vec![false; w * h];
    let mut queue = VecDeque::new();
    for (i, _) in seeds.iter().enumerate().filter(|(_, s)| **s) {
        if core[i] || off(image.px[i]) <= settings.tolerance * 2.0 {
            inside[i] = true;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        if settings.brush_only {
            break;
        }
        for j in beside(i, w, h) {
            if !inside[j]
                && off(image.px[j]) <= settings.tolerance * CLOSE
                && distance(image.px[j], image.px[i]) <= settings.edge
            {
                inside[j] = true;
                queue.push_back(j);
            }
        }
    }
    if !settings.brush_only {
        inside = under_stroke(image, (&inside, &seeds, &core), settings.radius);
    }
    let mut soft: Vec<f32> = inside
        .iter()
        .map(|&v| if v { 255.0 } else { 0.0 })
        .collect();
    blur::gaussian(&mut soft, w, h, 0.7);
    if !settings.brush_only {
        // Not a stroke of its own: the edge is where the picture has it.
        let faint = |i: usize| soft[i] / 255.0;
        soft = exact_edge(|i| image.px[i], &inside, (w, h), 3, faint);
        soft.iter_mut().for_each(|v| *v *= 255.0);
    }
    for (o, v) in out.iter_mut().zip(soft) {
        *o = (v + 0.5).clamp(0.0, 255.0) as u8;
    }
    out
}
