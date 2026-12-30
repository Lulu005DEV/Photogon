//! Works out one part of the finished picture, at any size.

use rayon::prelude::*;

use super::detail;
use super::knobs::{NOISE, SHARPNESS, TEXTURE};
use super::plan::Plan;
use super::space::{TO_SRGB, times};
use crate::depth::Px;
use crate::geom::IRect;

/// Pixels as they are shown: sRGB, not multiplied by their opacity.
#[derive(Clone, Default)]
pub struct Block {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Px>,
}

impl Block {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![[0.0; 4]; w * h],
        }
    }

    pub fn put(&mut self, x: usize, y: usize, part: &Self) {
        for (j, row) in part.px.chunks_exact(part.w).enumerate() {
            let at = (y + j) * self.w + x;
            self.px[at..at + part.w].copy_from_slice(row);
        }
    }

    pub fn colors(&self) -> Vec<[f32; 3]> {
        self.px.iter().map(|p| [p[0], p[1], p[2]]).collect()
    }
}

impl Plan {
    /// Pixels round a part that its own depend on.
    fn margin(&self, scale: f32) -> i32 {
        let d = &self.settings;
        let noise = d.noise[0] > 0.0 || d.noise[3] > 0.0 || self.uses(NOISE);
        let texture = self.uses(TEXTURE);
        let sharp = d.sharpen[0] > 0.0 || self.uses(SHARPNESS);
        let fringe = d.optics.purple > 0.0 || d.optics.green > 0.0;
        let far = if noise { 38.0 } else { 0.0 }
            + if texture { 16.0 } else { 0.0 }
            + if sharp { 8.0 } else { 0.0 }
            + if fringe { 6.0 } else { 0.0 };
        (far * scale).ceil() as i32 + i32::from(far > 0.0) * 2
    }

    /// `rect` of the finished picture at `scale` pixels to one of the full
    /// size.
    pub fn render(&self, rect: IRect, scale: f32) -> Block {
        let area = self.area(scale);
        let m = self.margin(scale);
        let wide =
            IRect::new(rect.x - m, rect.y - m, rect.w + 2 * m, rect.h + 2 * m).intersect(area);
        let (w, h) = (wide.w as usize, wide.h as usize);
        let (mut px, weights) = self.sample(wide, scale);
        self.expose(&mut px, &weights);
        let d = &self.settings;
        let noise = self.added(&weights, NOISE);
        detail::quiet(&mut px, w, h, &d.noise, scale, noise.as_deref());
        let y = detail::brightness(&px, w, h);
        let fine = self.uses(TEXTURE).then(|| detail::texture(&y, scale));
        let all = (area.w as f32, area.h as f32);
        px.par_iter_mut().enumerate().for_each(|(i, p)| {
            let k = self.knobs(&weights, i);
            let u = (wide.x as f32 + (i % w) as f32 + 0.5) / all.0;
            let v = (wide.y as f32 + (i / w) as f32 + 0.5) / all.1;
            let c = [p[0], p[1], p[2]];
            let c = self.light(c, (u, v), y.v[i], fine.as_ref().map_or(0.0, |f| f.v[i]), &k);
            let c = self.colors.apply(times(&TO_SRGB, c), &k);
            *p = [c[0], c[1], c[2], p[3]];
        });
        self.crisp(&mut px, w, h, scale, &weights);
        let mut out = cut(px, wide, rect);
        self.last(&mut out, rect, scale, all);
        out
    }
}

fn cut(px: Vec<Px>, wide: IRect, rect: IRect) -> Block {
    let (w, h) = (rect.w as usize, rect.h as usize);
    if wide == rect {
        return Block { w, h, px };
    }
    let mut out = Block::new(w, h);
    let (dx, dy) = ((rect.x - wide.x) as usize, (rect.y - wide.y) as usize);
    for (j, row) in out.px.chunks_exact_mut(w).enumerate() {
        let at = (dy + j) * wide.w as usize + dx;
        row.copy_from_slice(&px[at..at + w]);
    }
    out
}
