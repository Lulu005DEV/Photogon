//! Gaussian Blur with a large radius. What it leaves of a picture is so
//! smooth that it can be worked out for cells of a few pixels a side and drawn
//! from those, for a small part of the work. `blur::four_means` does the same
//! pixel by pixel; the two are less than half a step of 255 apart.

use rayon::prelude::*;

use super::blur4::running_mean4;
use super::work::Work;
use super::{blur, stop};
use crate::depth::Px;
use crate::doc::Document;
use crate::geom::IRect;
use crate::transform::premultiply;

/// From this radius on it is worth it.
pub(super) const FROM: f32 = 12.0;
/// The radius is at least so many cells.
const FINE: f32 = 6.0;
/// Cells beyond each edge that drawing pixels looks at.
const MORE: usize = 2;
/// Rows written at a time.
const BAND: i32 = 1_000_000;

/// The blurred picture in cells, premultiplied.
struct Soft {
    /// What was blurred, and the side of a cell.
    rect: IRect,
    step: i32,
    /// Cells across, with `MORE` at either end.
    width: usize,
    cells: Vec<Px>,
}

/// Blurs the layer of `work` where it is to change.
pub(super) fn gaussian(doc: &mut Document, work: &Work, radius: f32) {
    let soft = Soft::new(work, radius);
    let area = work.region;
    let band = (BAND / area.w.max(1)).max(32);
    let mut y = area.y;
    while y < area.bottom() && stop::wanted() {
        let part = IRect::new(area.x, y, area.w, band.min(area.bottom() - y));
        work.put_rows(doc, part, |y, out| soft.row(y, area.x, work.open, out));
        y += band;
        if y < area.bottom() {
            stop::note(0.5 + 0.5 * (y - area.y) as f32 / area.h as f32);
        }
    }
}

impl Soft {
    fn new(work: &Work, radius: f32) -> Self {
        let rect = work.region.inflate(work.reach).intersect(work.all);
        let step = 1 << (radius / FINE).log2().floor().max(0.0) as i32;
        let (w, h) = (rect.w as usize, rect.h);
        let across = w.div_ceil(step as usize);
        let down = (h + step - 1) / step;
        let wide = width_in_cells(radius, step as f32);
        // The rows of cells between the picture's outermost rows of pixels,
        // which go on beyond its edges.
        let line = |n: i32| {
            let from = match n {
                0 => vec![0],
                n if n > down => vec![h - 1],
                n => ((n - 1) * step..n * step).map(|y| y.min(h - 1)).collect(),
            };
            let (top, bottom) = (from[0], from[from.len() - 1]);
            let read = IRect::new(rect.x, rect.y + top, rect.w, bottom - top + 1);
            let px: Vec<Px> = work.source.read_canvas(read);
            let mut row = vec![[0.0f32; 4]; w];
            for y in &from {
                let line = &px[(y - top) as usize * w..][..w];
                for (sum, p) in row.iter_mut().zip(line) {
                    let p = premultiply(*p);
                    (0..4).for_each(|c| sum[c] += p[c]);
                }
            }
            row.iter_mut()
                .for_each(|p| *p = p.map(|v| v / from.len() as f32));
            let mut cells = vec![row[0]];
            cells.extend((0..across).map(|i| {
                let from = i * step as usize;
                let mut sum = [0.0f32; 4];
                for x in from..from + step as usize {
                    let p = row[x.min(w - 1)];
                    (0..4).for_each(|c| sum[c] += p[c]);
                }
                sum.map(|v| v / step as f32)
            }));
            cells.push(row[w - 1]);
            along(&cells, wide)
        };
        let rows: Vec<Vec<Px>> = (0..down + 2).into_par_iter().map(line).collect();
        stop::note(0.5);
        let width = across + 2 * MORE;
        let columns: Vec<Vec<Px>> = (0..width)
            .into_par_iter()
            .map(|x| {
                let column: Vec<Px> = rows.iter().map(|r| r[x]).collect();
                along(&column, wide)
            })
            .collect();
        let height = down as usize + 2 * MORE;
        let cells = (0..height)
            .flat_map(|y| columns.iter().map(move |c| c[y]))
            .collect();
        Self {
            rect,
            step,
            width,
            cells,
        }
    }

    /// The pixels of row `y` from `x` on.
    fn row(&self, y: i32, x: i32, open: bool, out: &mut [Px]) {
        let (first, weights) = self.place(y - self.rect.y);
        let mut line = vec![[0.0f32; 4]; self.width];
        for (n, weight) in weights.iter().enumerate() {
            let from = &self.cells[(first + n) * self.width..][..self.width];
            for (l, p) in line.iter_mut().zip(from) {
                (0..4).for_each(|c| l[c] += p[c] * weight);
            }
        }
        // The same few weights come again in every cell.
        let start = x - self.rect.x;
        let phases: Vec<[f32; 4]> = (0..self.step).map(|n| self.place(start + n).1).collect();
        for (n, slot) in out.iter_mut().enumerate() {
            let (first, _) = self.cell(start + n as i32);
            let w = phases[n % self.step as usize];
            let p = &line[first..first + 4];
            let mix = |c: usize| p[0][c] * w[0] + p[1][c] * w[1] + p[2][c] * w[2] + p[3][c] * w[3];
            *slot = [mix(0), mix(1), mix(2), mix(3).clamp(0.0, 1.0)];
            if !open {
                *slot = slot.map(|v| v.max(0.0));
            }
        }
    }

    /// The first of the four cells round pixel `at`, and how far it lies
    /// from the second to the third.
    fn cell(&self, at: i32) -> (usize, f32) {
        // Twice the distance from the middle of the first cell.
        let double = 2 * at + 1 - self.step;
        let whole = double.div_euclid(2 * self.step);
        let part = (double - whole * 2 * self.step) as f32 / (2 * self.step) as f32;
        ((whole + MORE as i32 - 1) as usize, part)
    }

    /// The same with the weights of a smooth curve through the cells
    /// (Catmull-Rom).
    fn place(&self, at: i32) -> (usize, [f32; 4]) {
        let (first, t) = self.cell(at);
        let (t2, t3) = (t * t, t * t * t);
        let weights = [
            0.5 * (-t3 + 2.0 * t2 - t),
            0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
            0.5 * (-3.0 * t3 + 4.0 * t2 + t),
            0.5 * (t3 - t2),
        ];
        (first, weights)
    }
}

/// How far a mean of that width spreads a point (the variance), counting its
/// outermost two in part.
fn spread(wide: f32) -> f64 {
    let half = f64::from(wide - 1.0) / 2.0;
    let (r, part) = (half.floor(), half - half.floor());
    let whole = r * (r + 1.0) * (2.0 * r + 1.0) / 3.0;
    (whole + 2.0 * part * (r + 1.0) * (r + 1.0)) / (2.0 * half + 1.0)
}

/// How wide each mean is, in cells, to spread as far as those of pixels do.
/// Gathering pixels in cells has blurred them a little already.
fn width_in_cells(radius: f32, step: f32) -> f32 {
    let step = f64::from(step);
    let gathered = (step * step - 1.0) / 12.0 / blur::MEANS as f64;
    let wanted = (spread(blur::mean_width(radius)) - gathered) / (step * step);
    let (mut low, mut high) = (1.0, 4.0 * FINE * FINE);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if spread(middle) < wanted {
            low = middle;
        } else {
            high = middle;
        }
    }
    high
}

/// The four means along a line whose first and last value go on for ever. Of
/// what lies beyond, `MORE` cells at either end come back.
fn along(line: &[Px], wide: f32) -> Vec<Px> {
    let more = blur::MEANS * (wide / 2.0).ceil() as usize + MORE;
    let (first, last) = (line[0], line[line.len() - 1]);
    let inner = &line[1..line.len() - 1];
    let mut from = vec![first; more];
    from.extend_from_slice(inner);
    from.resize(inner.len() + 2 * more, last);
    let mut to = from.clone();
    for _ in 0..blur::MEANS {
        running_mean4(&from, &mut to, wide);
        std::mem::swap(&mut from, &mut to);
    }
    from[more - MORE..more + inner.len() + MORE].to_vec()
}

#[cfg(test)]
#[path = "wide_tests.rs"]
mod tests;
