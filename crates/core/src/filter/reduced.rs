//! A rough preview of a filter on a large picture that is seen much smaller:
//! the filter runs on the picture reduced, with its lengths reduced too.

use rayon::prelude::*;

use super::apply::Plan;
use super::fx::{Fx, FxKind};
use super::work::Work;
use super::{Filter, Image};
use crate::depth::Px;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::transform::premultiply;

/// Rows of the picture written at a time.
const BAND: i32 = 512;

impl Fx {
    /// With every length `step` times smaller. `None` if one would become
    /// smaller than the filter knows.
    fn reduced(mut self, step: f32) -> Option<Self> {
        for (v, p) in self.values.iter_mut().zip(self.kind.spec().params) {
            if p.label.contains("(px)") && *v != 0.0 {
                let small = *v / step;
                *v = p.clamp(small);
                if (*v - small).abs() > small.abs() * 0.34 {
                    return None;
                }
            }
        }
        Some(self)
    }
}

impl Filter {
    /// The filter for a picture `step` times smaller, if there is one that
    /// does about the same to it.
    pub(crate) fn reduced(self, step: i32) -> Option<Self> {
        let s = step as f32;
        let whole = |r: u32| (r as f32 / s >= 0.75).then(|| (r as f32 / s).round() as u32);
        Some(match self {
            Self::GaussianBlur { radius } => Self::GaussianBlur { radius: radius / s },
            Self::UnsharpMask {
                radius,
                amount,
                threshold,
            } => Self::UnsharpMask {
                radius: radius / s,
                amount,
                threshold,
            },
            Self::HighPass { radius } => Self::HighPass { radius: radius / s },
            Self::BoxBlur { radius } => Self::BoxBlur {
                radius: whole(radius)?,
            },
            Self::Median { radius } => Self::Median {
                radius: whole(radius)?,
            },
            Self::Mosaic { cell } => Self::Mosaic { cell: whole(cell)? },
            Self::MotionBlur { angle, distance } => {
                // An odd number of steps would lie half a pixel off, which is
                // a lot of the whole picture's.
                let about = whole(distance)?;
                let near = [about, about + 1, about.saturating_sub(1)];
                let even = |d: &u32| super::stylize::count(angle, *d) % 2 == 0;
                Self::MotionBlur {
                    angle,
                    distance: near.into_iter().find(even).unwrap_or(about),
                }
            }
            Self::Vignette { .. } => self,
            // What they do is too fine to be seen on a small picture.
            Self::Sharpen { .. }
            | Self::FindEdges
            | Self::Emboss { .. }
            | Self::AddNoise { .. } => {
                return None;
            }
            Self::Fx(fx) if fx.kind == FxKind::Grain => return None,
            Self::Fx(fx) => Self::Fx(fx.reduced(s)?),
        })
    }
}

/// Filters the layer roughly: right when it is seen `step` times smaller or
/// smaller still. False if the filter cannot be done that way.
pub fn apply_reduced(doc: &mut Document, id: LayerId, filter: Filter, step: i32) -> bool {
    let halves = std::iter::successors(Some(step), |s| Some(s / 2));
    let found = halves
        .take_while(|s| *s >= 2)
        .find_map(|s| filter.reduced(s).map(|f| (f, s)));
    let Some(small) = found else {
        return false;
    };
    filter.in_mode(doc, id, |doc| run_reduced(doc, id, filter, small))
}

fn run_reduced(
    doc: &mut Document,
    id: LayerId,
    filter: Filter,
    (small, step): (Filter, i32),
) -> bool {
    let plan = Plan {
        reach: filter.reach(),
        fills: filter.fills(),
        spreads: filter.spreads(),
        only: None,
    };
    let Some(work) = Work::new(doc, id, plan) else {
        return false;
    };
    let down = |r: IRect| {
        let (x, y) = (r.x.div_euclid(step), r.y.div_euclid(step));
        let right = (r.right() + step - 1).div_euclid(step);
        let bottom = (r.bottom() + step - 1).div_euclid(step);
        IRect::new(x, y, right - x, bottom - y)
    };
    let rect = down(work.region.inflate(work.reach).intersect(work.all));
    let data = (0..rect.h)
        .into_par_iter()
        .flat_map_iter(|y| {
            let row = IRect::new(rect.x * step, (rect.y + y) * step, rect.w * step, step);
            means(
                &work.source.read_canvas(row),
                rect.w as usize,
                step as usize,
            )
        })
        .collect();
    let image = Image {
        rect,
        width: rect.w as usize,
        height: rect.h as usize,
        open: work.open,
        data,
    };
    let out = small.run(&image, down(work.canvas), down(work.frame));
    let at = |x: i32, y: i32| {
        let (x, y) = (x.div_euclid(step) - rect.x, y.div_euclid(step) - rect.y);
        out[y as usize * image.width + x as usize]
    };
    let area = work.region;
    let mut y = area.y;
    while y < area.bottom() {
        let part = IRect::new(area.x, y, area.w, BAND.min(area.bottom() - y));
        work.put(doc, part, at);
        y += BAND;
    }
    true
}

/// The means of `step` by `step` squares over `step` rows of pixels.
fn means(rows: &[Px], count: usize, step: usize) -> Vec<Px> {
    let mut sums = vec![[0.0f32; 4]; count];
    for row in rows.chunks_exact(count * step) {
        for (sum, square) in sums.iter_mut().zip(row.chunks_exact(step)) {
            for p in square {
                let p = premultiply(*p);
                (0..4).for_each(|k| sum[k] += p[k]);
            }
        }
    }
    let share = 1.0 / (step * step) as f32;
    sums.iter().map(|s| s.map(|v| v * share)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Layer;
    use crate::filter::apply_to_layer;

    fn picture() -> (Document, LayerId) {
        let (w, h) = (320, 256);
        let mut doc = Document::new(w as u32, h as u32, None);
        let mut layer = Layer::raster(doc.allocate_id(), "a");
        let data: Vec<[u8; 4]> = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let block = if (x / 53 + y / 61) % 2 == 0 { 190 } else { 40 };
                [block, (x / 2) as u8, y as u8, 255]
            })
            .collect();
        layer.write_canvas8(IRect::new(0, 0, w, h), &data);
        let id = doc.insert_top(layer);
        (doc, id)
    }

    /// The mean difference of the two ways, seen `step` times smaller.
    fn apart(filter: Filter, step: i32) -> Option<f32> {
        let (mut rough, id) = picture();
        let mut exact = rough.clone();
        if !apply_reduced(&mut rough, id, filter, step) {
            return None;
        }
        apply_to_layer(&mut exact, id, filter);
        let seen = |doc: &Document| {
            let canvas = doc.canvas();
            let layer = doc
                .layer(id)
                .cloned()
                .unwrap_or_else(|| Layer::raster(id, "a"));
            let row = |y| {
                let row = IRect::new(0, y * step, canvas.w, step);
                means(
                    &layer.read_canvas(row),
                    (canvas.w / step) as usize,
                    step as usize,
                )
            };
            (0..canvas.h / step).flat_map(row).collect::<Vec<_>>()
        };
        let (a, b) = (seen(&rough), seen(&exact));
        let sum: f32 = a.iter().zip(&b).map(|(p, q)| (p[0] - q[0]).abs()).sum();
        Some(sum / a.len() as f32)
    }

    #[test]
    fn a_rough_preview_looks_like_the_real_thing_from_afar() {
        let like = [
            Filter::GaussianBlur { radius: 12.0 },
            Filter::GaussianBlur { radius: 2.0 },
            Filter::Median { radius: 12 },
            Filter::HighPass { radius: 20.0 },
            Filter::UnsharpMask {
                radius: 10.0,
                amount: 1.0,
                threshold: 0,
            },
            Filter::MotionBlur {
                angle: 20.0,
                distance: 40,
            },
        ];
        for f in like {
            let d = apart(f, 4);
            assert!(d.is_some_and(|d| d < 0.02), "{f:?}: {d:?}");
        }
        let fine = Filter::AddNoise {
            amount: 0.3,
            gaussian: true,
            monochrome: true,
        };
        assert_eq!(apart(fine, 4), None);
        assert_eq!(apart(Filter::Median { radius: 1 }, 4), None);
    }
}
