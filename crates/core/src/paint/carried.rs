//! Blending something into a new place without giving it the colors of that
//! place. What was round it and came along takes on the tones it lies in now;
//! the thing itself keeps its colors.

use super::CloneSource;
use super::heal::{Tone, solve};
use crate::depth::Px;
use crate::doc::Document;
use crate::filter::distance::distance_to;
use crate::geom::{IRect, beside};
use crate::segment::{Image, cut_out_box};

/// So many pixels at the rim of the area are mixed.
const RIM: f32 = 2.5;

/// How much each pixel of `rect` belongs to the thing that is moved: what
/// stands out from what lies along the rim of the area. All zero when that is
/// nothing, or nearly everything.
fn thing(doc: &Document, source: &CloneSource, rect: IRect) -> Vec<f32> {
    let none = || vec![0.0; rect.area()];
    // Only where the source has something. Beyond that there is no rim.
    let more = rect.inflate((rect.w.min(rect.h) / 4).max(12));
    let seen = source.read(doc, more);
    let full = |x: i32, y: i32| seen[((y - more.y) * more.w + x - more.x) as usize][3] > 0.0;
    let (mid_x, mid_y) = (more.x + more.w / 2, more.y + more.h / 2);
    let across = (more.x..more.right()).filter(|&x| full(x, mid_y));
    let down = (more.y..more.bottom()).filter(|&y| full(mid_x, y));
    let ends = |v: Vec<i32>| v.first().copied().zip(v.last().copied());
    let Some(((left, right), (top, bottom))) = ends(across.collect()).zip(ends(down.collect()))
    else {
        return none();
    };
    let wide = IRect::from_corners(left, top, right + 1, bottom + 1);
    let part = rect.intersect(wide);
    if part.is_empty() {
        return none();
    }
    let px = source.read(doc, wide).into_iter();
    let image = Image::new(
        wide.w as usize,
        wide.h as usize,
        px.map(|p| [p[0], p[1], p[2]]).collect(),
    );
    let place = ((part.x - wide.x) as usize, (part.y - wide.y) as usize);
    let size = (part.w as usize, part.h as usize);
    let Some(mask) = cut_out_box(&image, (place.0, place.1, size.0, size.1)) else {
        return none();
    };
    let share = mask.iter().sum::<f32>() / part.area() as f32;
    if !(0.02..0.9).contains(&share) {
        return none();
    }
    let at = |i: usize| {
        let (x, y) = (rect.x + i as i32 % rect.w, rect.y + i as i32 / rect.w);
        let i = ((y - wide.y) * wide.w + x - wide.x) as usize;
        if wide.contains(x, y) { mask[i] } else { 0.0 }
    };
    (0..rect.area()).map(at).collect()
}

/// What to add to each pixel of `from`, the source's in `rect`, in the
/// covered part, and how much of it is shown there, so that it lies well on
/// `there`.
pub(super) fn blend(
    (doc, source, rect): (&Document, &CloneSource, IRect),
    (there, from): (&[Px], &[Px]),
    covered: &[u8],
) -> (Vec<Tone>, Vec<f32>) {
    let (w, h) = (rect.w as usize, rect.h as usize);
    let there_is = |i: usize| from[i][3] > 0.0;
    // Where the source ends the area ends, too, and what is there meets the
    // new place with its own last pixels.
    let last = |i: usize| covered[i] > 0 && there_is(i) && !beside(i, w, h).all(there_is);
    let fixed: Vec<bool> = (0..w * h)
        .map(|i| covered[i] == 0 || !there_is(i) || last(i))
        .collect();
    let mut tones: Vec<Tone> = (0..w * h)
        .map(|i| {
            let (d, s) = (there[i], from[i]);
            let usable = fixed[i] && d[3] > 0.0 && s[3] > 0.0;
            [0, 1, 2].map(|k| if usable { d[k] - s[k] } else { 0.0 })
        })
        .collect();
    let thing = thing(doc, source, rect);
    // The rim that lies on the thing says nothing about its surroundings.
    let on_ground = |i: usize| thing[i] < 0.1;
    let known: Vec<bool> = (0..w * h)
        .map(|i| fixed[i] && there_is(i) && on_ground(i))
        .collect();
    solve(&mut tones, &known, w, h);
    for (t, much) in tones.iter_mut().zip(&thing) {
        *t = t.map(|v| v * (1.0 - much));
    }
    let outside: Vec<bool> = (0..w * h)
        .map(|i| covered[i] == 0 || !there_is(i))
        .collect();
    let rim = distance_to(&outside, w, h);
    let shown = rim.iter().map(|d| (d / RIM).clamp(0.0, 1.0)).collect();
    (tones, shown)
}
