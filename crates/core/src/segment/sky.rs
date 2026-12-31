//! Select Sky without a model: the even part that hangs down from the top
//! edge, whatever its color, as far as the first strong edge. It does not
//! know what things are: a plain wall behind someone looks like a sky to it.

use super::cutout::{WORK_SIDE, enlarge};
use super::grabcut::{GrabCut, Hint, grabcut_led};
use super::image::{Image, edge_strength};
use super::object_edge::exact_object;
use super::sky_line::sky_line;
use crate::filter::distance::distance_to;
use crate::geom::beside;

/// How fast a place becomes less likely to be sky below the line, as a part
/// of the height.
const FADE: f32 = 0.06;
/// How likely sky is right below the line, and what the cut starts with.
const BELOW: f32 = 0.45;
const START: f32 = 0.5;

fn mean(image: &Image, on: impl Iterator<Item = usize>) -> ([f32; 3], usize) {
    let (mut sum, mut n) = ([0.0f32; 3], 0usize);
    for i in on {
        (0..3).for_each(|c| sum[c] += image.px[i][c]);
        n += 1;
    }
    (sum.map(|v| v / n.max(1) as f32), n)
}

fn light(p: [f32; 3]) -> f32 {
    p[0] * 0.3 + p[1] * 0.59 + p[2] * 0.11
}

/// Leaves and red walls are no sky.
fn can_be_sky([r, g, b]: [f32; 3]) -> bool {
    let green = g > r + 0.02 && g > b + 0.04;
    let red = g < r * 0.5 && b < r * 0.5;
    !green && !red
}

/// The blue or pale even part that hangs down from the top, for skies that
/// show between houses and trees only.
fn pale(image: &Image, edges: &[f32]) -> Vec<bool> {
    let (w, h) = (image.w, image.h);
    let like = |i: usize| {
        let [r, g, b] = image.px[i];
        let (high, low) = (r.max(g).max(b), r.min(g).min(b));
        let gray = high - low < high * 0.12;
        let blue = b >= r + 0.04 && b >= g && high > 0.35;
        edges[i] < 0.2 && (blue || (gray && high > 0.72))
    };
    let mut on = vec![false; w * h];
    let mut stack: Vec<usize> = (0..w).filter(|&i| like(i)).collect();
    stack.iter().for_each(|&i| on[i] = true);
    while let Some(i) = stack.pop() {
        for j in beside(i, w, h) {
            if !on[j] && like(j) {
                on[j] = true;
                stack.push(j);
            }
        }
    }
    on
}

/// How likely each place is sky if this much was found roughly.
fn led_by(on: &[bool], w: usize, h: usize) -> (Vec<Hint>, Vec<f32>) {
    let fade = (h as f32 * FADE).max(2.0);
    let away = distance_to(on, w, h);
    let cell = |i: usize| match on[i] {
        true => (Hint::Maybe, 1.0),
        false if i / w + 1 == h => (Hint::Background, 0.0),
        false => (Hint::Maybe, BELOW * (-away[i] / fade).exp()),
    };
    (0..w * h).map(cell).unzip()
}

/// The pieces of what is `want`ed, each as its places.
fn pieces(sky: &[bool], want: bool, w: usize, h: usize) -> Vec<Vec<usize>> {
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    for start in 0..w * h {
        if sky[start] != want || seen[start] {
            continue;
        }
        let (mut stack, mut cells) = (vec![start], Vec::new());
        seen[start] = true;
        while let Some(i) = stack.pop() {
            cells.push(i);
            for j in beside(i, w, h) {
                if sky[j] == want && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        out.push(cells);
    }
    out
}

/// Only what hangs together with the top edge stays, and gaps that look like
/// it and are not below it. Bright things all round which there is sky are
/// clouds or the sun.
fn tidy(sky: &mut [bool], image: &Image) {
    let (w, h) = (image.w, image.h);
    let (free, held): (Vec<_>, Vec<_>) = pieces(sky, true, w, h)
        .into_iter()
        .partition(|p| p.iter().any(|&i| i < w));
    let lowest = free.iter().flatten().max().map_or(0, |i| i / w);
    let (color, _) = mean(image, free.iter().flatten().copied());
    for piece in held {
        let (own, _) = mean(image, piece.iter().copied());
        let far = (0..3).any(|c| (own[c] - color[c]).abs() > 0.12);
        if far || piece.iter().any(|&i| i / w > lowest) {
            piece.iter().for_each(|&i| sky[i] = false);
        }
    }
    for hole in pieces(sky, false, w, h) {
        let side = |i: usize| i / w == 0 || i / w + 1 == h || i.is_multiple_of(w) || i % w + 1 == w;
        if hole.iter().any(|&i| side(i)) || hole.len() * 10 > w * h {
            continue;
        }
        let around = hole.iter().flat_map(|&i| beside(i, w, h));
        let (rim, _) = mean(image, around.filter(|&j| sky[j]));
        let (own, _) = mean(image, hole.iter().copied());
        if light(own) >= light(rim) {
            hole.iter().for_each(|&i| sky[i] = true);
        }
    }
}

/// The sky that `rough` shows, with its edges, if it can be one.
fn cut(image: &Image, edges: &[f32], rough: &[bool]) -> Option<Vec<bool>> {
    let (w, h) = (image.w, image.h);
    let (hints, map) = led_by(rough, w, h);
    let mut sky = grabcut_led(image, &hints, (&map, START), GrabCut::default());
    tidy(&mut sky, image);
    let (color, area) = mean(image, (0..w * h).filter(|&i| sky[i]));
    let top = sky[..w].iter().filter(|s| **s).count();
    // Without the rim, which is an edge in any case.
    let inner = |i: usize, want: bool| sky[i] == want && beside(i, w, h).all(|j| sky[j] == want);
    let uneven = |want: bool| {
        let on = (0..w * h).filter(|&i| inner(i, want)).map(|i| edges[i]);
        let (sum, n) = on.fold((0.0, 0.0f32), |(s, n), e| (s + e, n + 1.0));
        sum / n.max(1.0)
    };
    let little = top * 100 < w * 15 || area * 100 < w * h;
    // A warm sky is a clear one: wood and stone are not as even.
    let warm = color[0] > color[2] + 0.04;
    let even = uneven(true) < uneven(false) * 0.6 && !(warm && uneven(true) > 0.045);
    (!little && even && can_be_sky(color)).then_some(sky)
}

/// The sky on a reduced copy.
fn found(small: &Image) -> Option<Vec<bool>> {
    let (w, h) = (small.w, small.h);
    if w < 8 || h < 8 {
        return None;
    }
    let edges = edge_strength(small);
    let line = sky_line(small, &edges);
    let above: Vec<bool> = (0..w * h).map(|i| i / w < line[i % w]).collect();
    cut(small, &edges, &above).or_else(|| cut(small, &edges, &pale(small, &edges)))
}

fn enlarged(image: &Image, small: &Image, factor: usize, sky: &[bool]) -> Vec<f32> {
    let hard: Vec<f32> = sky.iter().map(|&s| f32::from(u8::from(s))).collect();
    let big = enlarge(&hard, small.w, small.h, factor, image.w, image.h);
    exact_object(image, &big, factor as f32)
}

/// A soft mask for the sky, or `None` if nothing even hangs down from the top.
pub fn find_sky(image: &Image) -> Option<Vec<f32>> {
    let (small, factor) = image.reduced(WORK_SIDE);
    let sky = found(&small)?;
    Some(enlarged(image, &small, factor, &sky))
}

/// The sky that a model has `seen` (0 to 1), which knows what is one but not
/// where it ends. Where this finds the same it is what both of them say, or
/// else the model's own, with the edges of the picture.
pub fn fit_sky(image: &Image, seen: &[f32]) -> Vec<f32> {
    let (small, factor) = image.reduced(WORK_SIDE);
    let middle = |v: usize, all: usize| (v * factor + factor / 2).min(all - 1);
    let on = |i: usize| {
        let (x, y) = (middle(i % small.w, image.w), middle(i / small.w, image.h));
        seen[y * image.w + x] > 0.5
    };
    let told: Vec<bool> = (0..small.w * small.h).map(on).collect();
    let own = found(&small).unwrap_or_default();
    let both: Vec<bool> = own.iter().zip(&told).map(|(a, b)| *a && *b).collect();
    let count = |v: &[bool]| v.iter().filter(|v| **v).count();
    let either = count(&own) + count(&told) - count(&both);
    match count(&both) * 2 > either {
        true => enlarged(image, &small, factor, &both),
        false => enlarged(image, &small, factor, &told),
    }
}
