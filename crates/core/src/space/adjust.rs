//! Adjustments on pictures that are not RGB.
//!
//! Levels, Curves and Brightness/Contrast work on the stored values, channel
//! by channel. What Photoshop does inside the others in these modes is not
//! published. Here, in CMYK, those that shift hues change cyan, magenta and
//! yellow and leave the black ink alone, so that black type stays black type.

use super::{Cmyk, Kind, Own, Space, inks};
use crate::adjust::lut::{self, Table, lookup};
use crate::adjust::{Adjustment, Mapper};
use crate::depth::Px;
use crate::rows::map;
use crate::tile::InkPx;

/// An adjustment made ready for many pixels.
pub trait Change<P>: Send + Sync {
    fn map(&self, p: P) -> P;
}

impl Change<Px> for Mapper {
    #[inline]
    fn map(&self, p: Px) -> Px {
        self.map(p)
    }
}

/// The same from a rule for one pixel.
pub type Rule<P> = Box<dyn Fn(P) -> P + Send + Sync>;

impl<P: Send + Sync> Change<P> for Rule<P> {
    fn map(&self, p: P) -> P {
        self(p)
    }
}

/// The colors a gradient map gives, by brightness.
pub(super) fn mapped<S: Space>(own: &Own, a: &Adjustment) -> Option<Vec<S::Px>> {
    let Adjustment::GradientMap { dark, light, ramp } = a else {
        return None;
    };
    let two = || crate::fill::ColorRamp::two(*dark, *light);
    let mut ramp = ramp.clone().unwrap_or_else(two);
    // A map recolours; it has no transparency of its own.
    ramp.stops.iter_mut().for_each(|s| s.color[3] = 255);
    ramp.clear.clear();
    Some(ramp.table_own::<S>(own))
}

pub(super) fn pick<T: Copy>(table: &[T], v: f32) -> T {
    table[(v.clamp(0.0, 1.0) * (table.len() - 1) as f32).round() as usize]
}

/// `[all, own...]` tables of Levels and Curves.
pub(super) fn tables(a: &Adjustment, own: &Own) -> Option<Box<[Table; 5]>> {
    lut::apart(a, own.eight).map(Box::new)
}

pub fn cmyk(a: &Adjustment, own: &Own) -> Rule<InkPx> {
    if let Some(t) = tables(a, own) {
        return Box::new(move |p| {
            let own = |k: usize, v: f32| lookup(&t[0], lookup(&t[k], v));
            [own(1, p[0]), own(2, p[1]), own(3, p[2]), p[3], own(4, p[4])]
        });
    }
    if let Some(table) = mapped::<Cmyk>(own, a) {
        return Box::new(move |p| {
            let mut to = pick(&table, bright(p));
            to[3] = p[3];
            to
        });
    }
    match a {
        Adjustment::Invert => Box::new(|p| [1.0 - p[0], 1.0 - p[1], 1.0 - p[2], p[3], 1.0 - p[4]]),
        Adjustment::BrightnessContrast { .. } | Adjustment::Posterize { .. } => {
            let each = a.mapper_in(own);
            Box::new(move |p| {
                let c = each.map([p[0], p[1], p[2], p[3]]);
                [c[0], c[1], c[2], p[3], each.map([p[4]; 4])[0]]
            })
        }
        Adjustment::Threshold { level } => {
            let level = f32::from(*level) / 255.0;
            Box::new(move |p| {
                let k = if bright(p) >= level { 1.0 } else { 0.0 };
                [1.0, 1.0, 1.0, p[3], k]
            })
        }
        Adjustment::ChannelMixer { mono, rows, inks } => {
            let rows = inks.as_deref().copied().unwrap_or_else(|| four_inks(rows));
            mixer(*mono, rows)
        }
        Adjustment::SelectiveColor { relative, shifts } => selective(*relative, *shifts),
        Adjustment::HueSaturation { colorize: true, .. } => {
            // The plain opposites of red, green and blue, with as much of the
            // color in the black ink as it can take: no profile has a say.
            // Over the last quarter of black the other inks fade out.
            let color = a.mapper();
            Box::new(move |p| {
                let [r, g, b, alpha] = color.map([p[0] * p[4], p[1] * p[4], p[2] * p[4], p[3]]);
                let k = r.max(g).max(b);
                let fades = (4.0 * k).min(1.0);
                let of = |v: f32| match k > 0.0 {
                    true => 1.0 - (1.0 - v / k) * fades,
                    false => 1.0,
                };
                [of(r), of(g), of(b), alpha, k]
            })
        }
        _ => {
            let on_cmy = a.mapper();
            Box::new(move |p| {
                let c = on_cmy.map([p[0], p[1], p[2], p[3]]);
                [c[0], c[1], c[2], p[3], p[4]]
            })
        }
    }
}

fn bright(p: InkPx) -> f32 {
    inks::gray([p[0], p[1], p[2], p[4]])
}

/// How much of each ink goes into each: rows are cyan, magenta, yellow, black
/// and the one of Monochrome, columns the four inks and a constant.
pub type InkRows = [[i32; 5]; 5];

/// Rows set for red, green and blue, for the inks opposite them.
fn four_inks(rows: &[[i32; 4]; 4]) -> InkRows {
    let row = |i: usize| {
        let [a, b, c, add] = rows[i];
        [a, b, c, 0, -add]
    };
    [row(0), row(1), row(2), [0, 0, 0, 100, 0], row(3)]
}

fn mixer(mono: bool, rows: InkRows) -> Rule<InkPx> {
    Box::new(move |p| {
        let ink = [p[0], p[1], p[2], p[4]].map(|v| 1.0 - v);
        let light = |row: [i32; 5]| {
            let sum: f32 = (0..4).map(|i| ink[i] * row[i] as f32).sum();
            (1.0 - (sum + row[4] as f32) / 100.0).clamp(0.0, 1.0)
        };
        if mono {
            [1.0, 1.0, 1.0, p[3], light(rows[4])]
        } else {
            [
                light(rows[0]),
                light(rows[1]),
                light(rows[2]),
                p[3],
                light(rows[3]),
            ]
        }
    })
}

fn selective(relative: bool, shifts: [[i32; 4]; 9]) -> Rule<InkPx> {
    Box::new(move |p| {
        let rgb = [0, 1, 2].map(|i| (p[i] * p[4]).clamp(0.0, 1.0));
        let weight = crate::adjust::families(rgb);
        let moved = |v: f32, n: usize| {
            let ink = 1.0 - v;
            let part = if relative { ink / 100.0 } else { 0.01 };
            let more = weight.iter().zip(&shifts).map(|(w, shift)| {
                // No family can take or add more ink than there is room for.
                w * (shift[n] as f32 * part).clamp(-ink, v)
            });
            (v - more.sum::<f32>()).clamp(0.0, 1.0)
        };
        [
            moved(p[0], 0),
            moved(p[1], 1),
            moved(p[2], 2),
            p[3],
            moved(p[4], 3),
        ]
    })
}

/// Adjustments that know nothing of inks and mix all colors: done on the
/// picture as it looks, and separated again.
pub fn through_rgb(a: &Adjustment, own: &Own, px: &[InkPx], done: Option<Vec<Px>>) -> Vec<InkPx> {
    let to = done.unwrap_or_else(|| {
        let mapper = a.mapper();
        map(&own.shown_inks(px), |p| mapper.map(*p))
    });
    let to = map(&to, |p| p.map(|v| v.clamp(0.0, 1.0)));
    own.inks(&to)
}

/// Whether an adjustment is of that kind.
pub fn needs_rgb(a: &Adjustment, own: &Own) -> bool {
    matches!(own.kind, Kind::Inks(_))
        && matches!(
            a,
            Adjustment::BlackWhite { .. }
                | Adjustment::ColorLookup(_)
                | Adjustment::MatchColor(_)
                | Adjustment::Exposure { .. }
                | Adjustment::Light(_)
                | Adjustment::Equalize { .. }
        )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "adjust_tests.rs"]
mod tests;
