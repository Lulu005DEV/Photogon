//! Edge-aware region growing from a brush stroke: Quick Selection and the
//! Selection Brush. It learns the colour under the stroke and spreads to
//! neighbours that match it, without stepping across a strong edge. Of that
//! `stroke_cut` keeps the thing the stroke is on.

use std::collections::VecDeque;

use super::exact::exact_edge;
use super::image::Image;
use super::stroke_cut::under_stroke;
use crate::filter::blur;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionSettings {
    /// Brush radius in pixels.
    pub radius: f32,
    /// Largest colour distance from the stroke's average (0..1).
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
    let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
    for (p, _) in image.px.iter().zip(&core).filter(|(_, c)| **c) {
        (0..3).for_each(|c| sum[c] += p[c]);
        n += 1.0;
    }
    if n == 0.0 {
        return out;
    }
    let mean = sum.map(|s| s / n);
    let mut inside = vec![false; w * h];
    let mut queue = VecDeque::new();
    for (i, _) in seeds.iter().enumerate().filter(|(_, s)| **s) {
        if distance(image.px[i], mean) <= settings.tolerance * 2.0 {
            inside[i] = true;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        if settings.brush_only {
            break;
        }
        let (x, y) = (i % w, i / w);
        let near = [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ];
        for j in near.into_iter().flatten() {
            if !inside[j]
                && distance(image.px[j], mean) <= settings.tolerance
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
