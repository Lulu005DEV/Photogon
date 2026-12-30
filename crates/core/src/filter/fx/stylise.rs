//! Oil Paint, Solarize and Trace Contour.

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{bounded, luma, map};
use super::{Ctx, Values};
use crate::filter::Image;

static OIL: Spec = Spec::new(
    "Oil Paint",
    Group::Stylise,
    &[
        Param::int("Brush size (px)", 1, 12, 4),
        Param::int("Detail levels", 4, 64, 20),
    ],
)
.reach(Reach::Setting(0, 1.0))
.basic()
.tip("Each pixel takes the average color of the most common brightness level around it. There are no bristle or lighting controls.");

static SOLARIZE: Spec = Spec::new(
    "Solarize",
    Group::Stylise,
    &[Param::float("Threshold (%)", 0.0, 100.0, 50.0)],
)
.instant()
.tip("Tones brighter than the threshold are turned into their negative.");

static CONTOUR: Spec = Spec::new(
    "Trace Contour",
    Group::Stylise,
    &[
        Param::int("Level", 0, 255, 128),
        Param::choice("Edge", &["Lower", "Upper"], 0),
    ],
)
.reach(Reach::Fixed(1))
.tip("Draws a thin line in each color channel where it crosses the level: the line is dark in that channel, on white.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::OilPaint => Some(&OIL),
        FxKind::Solarize => Some(&SOLARIZE),
        FxKind::TraceContour => Some(&CONTOUR),
        _ => None,
    }
}

fn oil(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (r, bins) = (v[0] as isize, (v[1] as usize).clamp(2, 64));
    map(image, |x, y| {
        let mut count = [0u32; 64];
        let mut sum = [[0.0f32; 4]; 64];
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r + r {
                    continue;
                }
                let p = image.at(x + dx, y + dy);
                let bin = ((luma(p) * (bins - 1) as f32).round() as usize).min(bins - 1);
                count[bin] += 1;
                sum[bin].iter_mut().zip(p).for_each(|(s, c)| *s += c);
            }
        }
        let best = (0..bins).max_by_key(|&b| count[b]).unwrap_or(0);
        let n = count[best].max(1) as f32;
        sum[best].map(|s| s / n)
    })
}

/// A premultiplied pixel as straight colour.
fn straight(p: [f32; 4]) -> [f32; 3] {
    let a = p[3].max(1e-6);
    [p[0] / a, p[1] / a, p[2] / a]
}

fn solarize(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let t = v[0] / 100.0;
    map(image, |x, y| {
        let p = image.at(x, y);
        let c = straight(p).map(|c| if c > t { 1.0 - c } else { c });
        bounded([c[0] * p[3], c[1] * p[3], c[2] * p[3], p[3]])
    })
}

fn contour(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (level, upper) = (v[0] / 255.0, v[1] >= 0.5);
    map(image, |x, y| {
        let p = image.at(x, y);
        let here = straight(p);
        let near =
            [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(dx, dy)| straight(image.at(x + dx, y + dy)));
        let ink: [f32; 3] = std::array::from_fn(|c| {
            let above = here[c] > level;
            let crossing = near.iter().any(|n| (n[c] > level) != above);
            if crossing && above == upper { 0.0 } else { 1.0 }
        });
        bounded([ink[0] * p[3], ink[1] * p[3], ink[2] * p[3], p[3]])
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::OilPaint => Some(oil(image, v)),
        FxKind::Solarize => Some(solarize(image, v)),
        FxKind::TraceContour => Some(contour(image, v)),
        _ => None,
    }
}
