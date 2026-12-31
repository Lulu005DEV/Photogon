//! Focus Area: selects what is in focus. How blurred an edge is shows by how
//! much of it is left after a little more blur: nearly all of a soft edge and
//! much less of a crisp one (the idea is from Zhuo and Sim, "Defocus map
//! estimation from a single image", 2011). An even part has no edges to tell
//! by. It belongs to what goes round it, and to what looks like it.

use rayon::prelude::*;

use super::banded_cut::Field;
use super::color_model::Model;
use super::cutout::{WORK_SIDE, enlarge};
use super::image::Image;
use super::object_edge::exact_object;
use crate::filter::blur::{box_blur, gaussian};

/// The blur that is added to tell crisp edges from soft ones.
const MORE: f32 = 1.0;
/// The least blur an edge is taken to have, in pixels.
const CRISP: f32 = 0.65;
/// Edges are looked at on a copy of at most this size.
const EDGE_SIDE: usize = 1400;
/// The colors of what is in focus and of the rest are learned this often.
const ROUNDS: usize = 3;
/// How much the edges count beside the colors.
const EDGES: f64 = 9.0;

/// The edges of a picture: how strong each pixel on one is, and how wide the
/// blur there is, in pixels. Zero strength is no edge.
struct Edges {
    strength: Vec<f32>,
    blur: Vec<f32>,
}

fn slopes(v: &[f32], w: usize, h: usize) -> Vec<(f32, f32)> {
    let at = |x: usize, y: usize| v[y.min(h - 1) * w + x.min(w - 1)];
    let one = |i: usize| {
        let (x, y) = (i % w, i / w);
        let dx = at(x + 1, y) - at(x.saturating_sub(1), y);
        let dy = at(x, y + 1) - at(x, y.saturating_sub(1));
        (dx / 2.0, dy / 2.0)
    };
    (0..w * h).into_par_iter().map(one).collect()
}

fn edges(image: &Image, noise: f32) -> Edges {
    let (w, h) = (image.w, image.h);
    let mut light = image.luma();
    gaussian(&mut light, w, h, noise * 0.1);
    let before = slopes(&light, w, h);
    gaussian(&mut light, w, h, MORE);
    let after = slopes(&light, w, h);
    let size = |s: &(f32, f32)| s.0.hypot(s.1);
    let least = 0.012 + noise * 0.003;
    let one = |i: usize| {
        let own = size(&before[i]);
        let (x, y) = (i % w, i / w);
        if own < least || x == 0 || y == 0 || x + 1 == w || y + 1 == h {
            return (0.0, 0.0);
        }
        // Only the ridge of an edge: beside it the measure is wrong.
        let step = match before[i].0.abs() > before[i].1.abs() {
            true => 1,
            false => w,
        };
        if own < size(&before[i - step]) || own < size(&before[i + step]) {
            return (0.0, 0.0);
        }
        let left = own / size(&after[i]).max(1e-6);
        let blur = MORE / (left * left - 1.0).max(1e-3).sqrt();
        (own, blur.min(20.0))
    };
    let (strength, blur) = (0..w * h).into_par_iter().map(one).unzip();
    Edges { strength, blur }
}

impl Edges {
    /// How wide the blur of the crispest edges is.
    fn crispest(&self) -> Option<f32> {
        let on = self.strength.iter().zip(&self.blur);
        let mut all: Vec<(f32, f32)> = on
            .filter(|(s, _)| **s > 0.0)
            .map(|(s, b)| (*b, *s))
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let whole: f32 = all.iter().map(|a| a.1).sum();
        let mut sum = 0.0;
        let far = |a: &&(f32, f32)| {
            sum += a.1;
            sum > whole * 0.15
        };
        all.iter().find(far).map(|a| a.0)
    }
}

/// From -1 (soft edges only) to 1 (crisp ones only) for each cell of the
/// small copy, and how much there is to tell it by.
fn told(edges: &Edges, limit: f32, (w, k): (usize, usize), (sw, sh): (usize, usize)) -> Vec<f32> {
    let (mut crisp, mut soft) = (vec![0.0f32; sw * sh], vec![0.0f32; sw * sh]);
    for (i, (s, b)) in edges.strength.iter().zip(&edges.blur).enumerate() {
        if *s > 0.0 {
            let cell = i / w / k * sw + i % w / k;
            // The blur is not measured so exactly that the limit were sharp.
            let is = ((limit * 1.3 - b) / (limit * 0.6)).clamp(0.0, 1.0);
            crisp[cell] += s * is;
            soft[cell] += s * (1.0 - is);
        }
    }
    let reach = (sw.max(sh) / 75).max(1);
    box_blur(&mut crisp, sw, sh, reach);
    box_blur(&mut soft, sw, sh, reach);
    let little = 0.004;
    crisp
        .iter()
        .zip(&soft)
        .map(|(c, s)| (c - s) / (c + s + little))
        .collect()
}

/// How well each cell is kept from the rim of the picture by crisp edges and
/// soft ones: 0 where the way there is free, and up to 1.
fn enclosed(told: &[f32], sw: usize, sh: usize) -> Vec<f32> {
    let rim = |i: usize| i < sw || i >= sw * (sh - 1) || i.is_multiple_of(sw) || i % sw + 1 == sw;
    let cost = |i: usize| told[i].max(0.0);
    let mut way: Vec<f32> = (0..sw * sh)
        .map(|i| if rim(i) { cost(i) } else { 9.0 })
        .collect();
    // The least that the worst place on the way can be, there and back.
    for turn in 0..6 {
        for n in 0..sw * sh {
            let i = if turn % 2 == 0 { n } else { sw * sh - 1 - n };
            for j in crate::geom::beside(i, sw, sh) {
                way[i] = way[i].min(way[j].max(cost(i)));
            }
        }
    }
    way
}

fn cut(small: &Image, told: &[f32]) -> Vec<bool> {
    let (w, h) = (small.w, small.h);
    let kept = enclosed(told, w, h);
    let lean: Vec<f64> = told
        .iter()
        .zip(&kept)
        .map(|(t, k)| f64::from(if *t > -0.2 { t.max(*k * 0.8) } else { *t }) - 0.25)
        .collect();
    let mut on: Vec<bool> = lean.iter().map(|l| *l > 0.0).collect();
    let mut field = Field {
        w,
        h,
        px: small.px.clone(),
        costs: Vec::new(),
    };
    for _ in 0..ROUNDS {
        let of = |want: bool| -> Vec<[f32; 3]> {
            let own = small.px.iter().zip(&on).filter(|(_, o)| **o == want);
            own.map(|(p, _)| *p).collect()
        };
        let (inside, outside) = (of(true), of(false));
        if inside.is_empty() || outside.is_empty() {
            break;
        }
        let (object, rest) = (Model::fit(&inside, 6), Model::fit(&outside, 6));
        let cost = |i: usize| {
            let by = (rest.cost(small.px[i]) - object.cost(small.px[i])).clamp(-2.5, 2.5);
            let all = by + lean[i] * EDGES;
            (all.max(0.0), (-all).max(0.0))
        };
        field.costs = (0..w * h).map(cost).collect();
        on = field.cut_in_two_steps();
    }
    on
}

/// Coverage 0..=255. `range` (0..=10) widens what counts as in focus;
/// `noise` (0..=10) ignores fine grain.
pub fn focus_area(image: &Image, range: f32, noise: f32) -> Vec<u8> {
    let (range, noise) = (range.clamp(0.0, 10.0), noise.clamp(0.0, 10.0));
    let (seen, first) = image.reduced(EDGE_SIDE);
    let edges = edges(&seen, noise);
    let Some(crispest) = edges.crispest() else {
        return vec![0; image.w * image.h];
    };
    // Even the crispest edge of a photo is about this wide, and grain is not.
    // At the end of the range every edge is in focus.
    let limit = crispest.max(CRISP) * (1.15 + range * 0.15 + (range / 10.0).powi(4) * 12.0);
    let (small, k) = seen.reduced(WORK_SIDE);
    let told = told(&edges, limit, (seen.w, k), (small.w, small.h));
    let on = cut(&small, &told);
    let hard: Vec<f32> = on.iter().map(|&s| f32::from(u8::from(s))).collect();
    let big = enlarge(&hard, small.w, small.h, k * first, image.w, image.h);
    let mask = exact_object(image, &big, (k * first) as f32);
    mask.iter().map(|&v| (v * 255.0 + 0.5) as u8).collect()
}
