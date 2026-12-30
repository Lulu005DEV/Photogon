//! Strokes that only touch colours like the one under the brush: the
//! Background Eraser and the Colour Replacement tool.

use super::similar_kinds::{Limits, Sampling};
use super::stroke::Stroke;
use crate::depth::Px;
use crate::geom::IRect;

/// How a stroke picks the pixels it works on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Similar {
    /// Largest channel difference that still counts as the same colour, 0 to 1.
    pub tolerance: f32,
    pub sampling: Sampling,
    pub limits: Limits,
    /// The background color, for `Sampling::Swatch`.
    pub swatch: Px,
    /// Pixels closer to this colour than to the sampled one are left alone.
    pub protect: Option<Px>,
}

fn apart(a: Px, b: Px) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max)
}

/// How far past the tolerance a colour still counts for something.
const SOFT: f32 = 0.08;

/// How alike a pixel is to the sample: 1 inside the tolerance, fading to 0
/// just past it. A pixel with nothing in it is never alike.
fn likeness(pixel: Px, sample: Px, tolerance: f32, soft: f32) -> f32 {
    if pixel[3] <= 0.0 {
        return 0.0;
    }
    (1.0 - (apart(pixel, sample) - tolerance) / soft).clamp(0.0, 1.0)
}

/// Which places can be walked to from the middle over open ones.
fn reached(open: &[bool], w: usize, from: usize) -> Vec<bool> {
    let mut seen = vec![false; open.len()];
    let mut todo = vec![from];
    while let Some(i) = todo.pop() {
        if seen[i] || !open[i] {
            continue;
        }
        seen[i] = true;
        if i % w > 0 {
            todo.push(i - 1);
        }
        if i % w + 1 < w {
            todo.push(i + 1);
        }
        if i >= w {
            todo.push(i - w);
        }
        if i + w < open.len() {
            todo.push(i + w);
        }
    }
    seen
}

/// How steeply the colours change at each place, 0 to 1.
fn steepness(px: &[Px], w: usize) -> Vec<f32> {
    let h = px.len() / w;
    let at = |x: usize, y: usize| px[y.min(h - 1) * w + x.min(w - 1)];
    let one = |i: usize| {
        let (x, y) = (i % w, i / w);
        let (left, up) = (x.saturating_sub(1), y.saturating_sub(1));
        let across = apart(at(left, y), at(x + 1, y));
        across.max(apart(at(x, up), at(x, y + 1)))
    };
    (0..px.len()).map(one).collect()
}

impl Similar {
    /// How much each of the pixels counts, for a brush whose middle is at
    /// `middle`; `None` there is outside of them.
    fn weigh(&self, px: &[Px], w: usize, middle: Option<usize>, sample: Px) -> Vec<f32> {
        let sharp = self.limits == Limits::FindEdges;
        let soft = if sharp { SOFT * 0.25 } else { SOFT };
        let mut all: Vec<f32> = px
            .iter()
            .map(|&p| likeness(p, sample, self.tolerance, soft))
            .collect();
        if self.limits != Limits::Discontiguous {
            let Some(middle) = middle else {
                return vec![0.0; px.len()];
            };
            let steep = if sharp { steepness(px, w) } else { Vec::new() };
            // An edge is a change too steep to be a shade of the same colour.
            let wall = (self.tolerance * 0.75).max(0.06);
            let open: Vec<bool> = (0..px.len())
                .map(|i| all[i] > 0.0 && steep.get(i).is_none_or(|s| *s < wall || i == middle))
                .collect();
            let mut inside = reached(&open, w, middle);
            if sharp {
                // The pixels right at the edge belong to it as well.
                let core = inside.clone();
                for (i, slot) in inside.iter_mut().enumerate() {
                    let beside = (i % w > 0 && core[i - 1])
                        || (i % w + 1 < w && core[i + 1])
                        || (i >= w && core[i - w])
                        || core.get(i + w).is_some_and(|v| *v);
                    *slot |= beside;
                }
            }
            for (v, inside) in all.iter_mut().zip(&inside) {
                *v *= f32::from(u8::from(*inside));
            }
        }
        if let Some(own) = self.protect {
            for (v, p) in all.iter_mut().zip(px) {
                *v *= ((apart(*p, own) - apart(*p, sample)) / SOFT).clamp(0.0, 1.0);
            }
        }
        all
    }
}

impl Stroke {
    /// How alike each pixel of `rect` is to the sampled colour, for the dab
    /// centred at `centre`. `None` when the stroke is not colour-limited.
    pub(super) fn likeness_rect(&mut self, rect: IRect, centre: (f32, f32)) -> Option<Vec<f32>> {
        let (spec, mut sample) = self.similar?;
        let (ox, oy) = self.offset;
        let middle = (centre.0.floor() as i32, centre.1.floor() as i32);
        if spec.sampling == Sampling::Swatch {
            sample = Some(spec.swatch);
        } else if sample.is_none() || spec.sampling == Sampling::Continuous {
            let spot = IRect::new(middle.0 - ox, middle.1 - oy, 1, 1);
            let under = self.own.look(&self.base, spot)[0];
            if under[3] > 0.0 {
                sample = Some(under);
            }
        }
        self.similar = Some((spec, sample));
        let pixels = self.own.look(&self.base, rect.translate(-ox, -oy));
        let within = rect
            .contains(middle.0, middle.1)
            .then(|| ((middle.1 - rect.y) * rect.w + middle.0 - rect.x) as usize);
        Some(match sample {
            Some(s) => spec.weigh(&pixels, rect.w as usize, within, s),
            // Nothing to compare with yet: the stroke is over empty pixels.
            None => vec![0.0; pixels.len()],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inside_the_tolerance_counts_fully_and_far_colours_not_at_all() {
        let red = [0.8, 0.1, 0.1, 1.0];
        let alike = |p: Px, t: f32| likeness(p, red, t, SOFT);
        assert_eq!(alike([0.85, 0.1, 0.1, 1.0], 0.1), 1.0);
        assert_eq!(alike([0.1, 0.1, 0.8, 1.0], 0.1), 0.0);
        let edge = alike([0.93, 0.1, 0.1, 1.0], 0.1);
        assert!(edge > 0.0 && edge < 1.0);
        assert_eq!(alike([0.8, 0.1, 0.1, 0.0], 0.5), 0.0);
    }

    /// White, a black wall at 4 and 5, white, and a gray at the far end.
    fn row() -> Vec<Px> {
        let gray = |v: f32| [v, v, v, 1.0];
        [1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.7, 0.7]
            .map(gray)
            .to_vec()
    }

    #[test]
    fn contiguous_stops_at_a_wall_and_discontiguous_does_not() {
        let mut s = Similar {
            tolerance: 0.1,
            limits: Limits::Discontiguous,
            ..Similar::default()
        };
        let sum = |s: &Similar| s.weigh(&row(), 10, Some(1), [1.0; 4]).iter().sum::<f32>();
        assert_eq!(sum(&s), 6.0);
        s.limits = Limits::Contiguous;
        assert_eq!(sum(&s), 4.0);
        assert!(
            s.weigh(&row(), 10, None, [1.0; 4])
                .iter()
                .all(|v| *v == 0.0)
        );
    }

    #[test]
    fn find_edges_stops_where_the_colour_jumps_though_it_is_within_reach() {
        let mut s = Similar {
            tolerance: 0.35,
            limits: Limits::Contiguous,
            ..Similar::default()
        };
        let far = |s: &Similar| s.weigh(&row(), 10, Some(6), [1.0; 4])[9];
        assert_eq!(far(&s), 1.0, "0.7 is within the tolerance");
        s.limits = Limits::FindEdges;
        assert_eq!(far(&s), 0.0, "but behind an edge");
        assert_eq!(s.weigh(&row(), 10, Some(6), [1.0; 4])[7], 1.0);
    }

    #[test]
    fn a_protected_colour_is_left_alone_though_it_is_alike() {
        let gray = [0.7, 0.7, 0.7, 1.0];
        let s = Similar {
            tolerance: 0.5,
            limits: Limits::Discontiguous,
            protect: Some(gray),
            ..Similar::default()
        };
        let all = s.weigh(&row(), 10, Some(0), [1.0; 4]);
        assert_eq!((all[0], all[8]), (1.0, 0.0));
    }
}
