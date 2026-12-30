//! A small RGB image for the segmentation code, and edge detection on it.

use crate::composite::render_look;
use crate::depth::Px;
use crate::doc::Document;
use crate::geom::IRect;

/// Straight RGB in 0..=1, row by row. Transparent areas are mid grey.
#[derive(Clone, Debug)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f32; 3]>,
}

impl Image {
    pub fn new(w: usize, h: usize, px: Vec<[f32; 3]>) -> Self {
        debug_assert_eq!(px.len(), w * h);
        Self { w, h, px }
    }

    /// The visible picture (all layers) over `rect`.
    pub fn from_doc(doc: &Document, rect: IRect) -> Self {
        Self::over_grey(render_look(doc, rect), rect)
    }

    /// Only the active layer over `rect`; the visible picture if that layer
    /// has no pixels of its own.
    pub fn from_active(doc: &Document, rect: IRect) -> Self {
        match doc.active_layer().filter(|l| !l.pixel_bounds().is_empty()) {
            Some(layer) => Self::over_grey(doc.layer_shown(layer, rect), rect),
            None => Self::from_doc(doc, rect),
        }
    }

    fn over_grey(px: Vec<Px>, rect: IRect) -> Self {
        let px = px
            .iter()
            .map(|p| {
                let a = p[3].clamp(0.0, 1.0);
                [0, 1, 2].map(|c| p[c].clamp(0.0, 1.0) * a + 0.5 * (1.0 - a))
            })
            .collect();
        Self::new(rect.w as usize, rect.h as usize, px)
    }

    pub fn at(&self, x: usize, y: usize) -> [f32; 3] {
        self.px[y * self.w + x]
    }

    pub fn luma(&self) -> Vec<f32> {
        self.px
            .iter()
            .map(|p| 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2])
            .collect()
    }

    /// Box-filter reduction so the longest side is at most `longest`.
    /// Returns the smaller image and the factor it was reduced by.
    pub fn reduced(&self, longest: usize) -> (Self, usize) {
        let factor = self.w.max(self.h).div_ceil(longest.max(1)).max(1);
        if factor == 1 {
            return (self.clone(), 1);
        }
        let (w, h) = (self.w.div_ceil(factor), self.h.div_ceil(factor));
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let (mut sum, mut n) = ([0.0f32; 3], 0.0);
                for yy in (y * factor)..((y + 1) * factor).min(self.h) {
                    for xx in (x * factor)..((x + 1) * factor).min(self.w) {
                        let p = self.at(xx, yy);
                        (0..3).for_each(|c| sum[c] += p[c]);
                        n += 1.0;
                    }
                }
                px.push(sum.map(|s| s / n));
            }
        }
        (Self::new(w, h, px), factor)
    }
}

/// Largest colour step to a neighbour at each pixel (Sobel on each channel),
/// scaled so that a full black-to-white edge is about 1.
pub fn edge_strength(image: &Image) -> Vec<f32> {
    let (w, h) = (image.w, image.h);
    let get = |x: i64, y: i64, c: usize| {
        let (x, y) = (
            x.clamp(0, w as i64 - 1) as usize,
            y.clamp(0, h as i64 - 1) as usize,
        );
        image.px[y * w + x][c]
    };
    let mut out = vec![0.0; w * h];
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let mut best = 0.0f32;
            for c in 0..3 {
                let gx = get(x + 1, y - 1, c) + 2.0 * get(x + 1, y, c) + get(x + 1, y + 1, c)
                    - get(x - 1, y - 1, c)
                    - 2.0 * get(x - 1, y, c)
                    - get(x - 1, y + 1, c);
                let gy = get(x - 1, y + 1, c) + 2.0 * get(x, y + 1, c) + get(x + 1, y + 1, c)
                    - get(x - 1, y - 1, c)
                    - 2.0 * get(x, y - 1, c)
                    - get(x + 1, y - 1, c);
                best = best.max((gx * gx + gy * gy).sqrt() / 4.0);
            }
            out[y as usize * w + x as usize] = best;
        }
    }
    out
}
