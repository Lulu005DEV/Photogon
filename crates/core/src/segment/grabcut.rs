//! GrabCut-style cut-out: colour models for "object" and "background" are
//! fitted to the pixels labelled so far, a graph cut then relabels the
//! undecided pixels, and the two steps repeat.

use super::color_model::Model;
use super::image::Image;
use super::maxflow::Graph;

/// What is known about a pixel before cutting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    Background,
    Object,
    /// Undecided; starts as object.
    Maybe,
}

#[derive(Clone, Copy, Debug)]
pub struct GrabCut {
    pub iterations: usize,
    pub components: usize,
    /// How strongly neighbours of similar colour are held together.
    pub smoothness: f64,
}

impl Default for GrabCut {
    fn default() -> Self {
        Self {
            iterations: 4,
            components: 5,
            smoothness: 40.0,
        }
    }
}

/// Cuts the object out. `hints` has one entry per pixel; the result is true
/// where the object is.
pub fn grabcut(image: &Image, hints: &[Hint], settings: GrabCut) -> Vec<bool> {
    let start = hints.iter().map(|&k| k != Hint::Background).collect();
    cut(image, hints, (start, None), settings)
}

/// How much a pixel's place on the map counts beside its colour.
const LEAN: f64 = 5.0;

/// The same, led by a map of how likely each pixel is part of the object: it
/// starts with those above `limit`, and leans towards the map after that.
pub(super) fn grabcut_led(
    image: &Image,
    hints: &[Hint],
    (map, limit): (&[f32], f32),
    settings: GrabCut,
) -> Vec<bool> {
    let start = hints
        .iter()
        .zip(map)
        .map(|(&k, &v)| k == Hint::Object || (k == Hint::Maybe && v > limit))
        .collect();
    let lean = map
        .iter()
        .map(|v| f64::from(v - limit) * LEAN)
        .collect::<Vec<_>>();
    cut(image, hints, (start, Some(&lean)), settings)
}

fn cut(
    image: &Image,
    hints: &[Hint],
    (start, lean): (Vec<bool>, Option<&Vec<f64>>),
    settings: GrabCut,
) -> Vec<bool> {
    let (w, h) = (image.w, image.h);
    let mut object: Vec<bool> = start;
    if w < 2 || h < 2 || hints.len() != w * h {
        return object;
    }
    let links = neighbour_weights(image, settings.smoothness);
    for _ in 0..settings.iterations {
        let pick = |want: bool| -> Vec<[f32; 3]> {
            image
                .px
                .iter()
                .zip(&object)
                .filter(|(_, o)| **o == want)
                .map(|(p, _)| *p)
                .collect()
        };
        let (inside, outside) = (pick(true), pick(false));
        if inside.is_empty() || outside.is_empty() {
            break;
        }
        let (fg, bg) = (
            Model::fit(&inside, settings.components),
            Model::fit(&outside, settings.components),
        );
        let (s, t) = (w * h, w * h + 1);
        let mut graph = Graph::new(w * h + 2);
        for (i, hint) in hints.iter().enumerate() {
            let (to_object, to_background) = match hint {
                Hint::Background => (0.0, 1e9),
                Hint::Object => (1e9, 0.0),
                Hint::Maybe => {
                    let by = lean.map_or(0.0, |l| l[i]);
                    // Costs can be below zero, which a graph cannot have.
                    let (a, b) = (bg.cost(image.px[i]) + by, fg.cost(image.px[i]));
                    let low = a.min(b).min(0.0);
                    (a - low, b - low)
                }
            };
            graph.add_edge(s, i, to_object, 0.0);
            graph.add_edge(i, t, to_background, 0.0);
        }
        for &(a, b, weight) in &links {
            graph.add_edge(a, b, weight, weight);
        }
        graph.max_flow(s, t);
        let side = graph.source_side(s);
        object = side[..w * h].to_vec();
    }
    object
}

/// Weights between touching pixels: high where colours match.
fn neighbour_weights(image: &Image, gamma: f64) -> Vec<(usize, usize, f64)> {
    let (w, h) = (image.w, image.h);
    let diff = |a: usize, b: usize| -> f64 {
        (0..3)
            .map(|c| f64::from((image.px[a][c] - image.px[b][c]) * 255.0).powi(2))
            .sum()
    };
    let mut pairs = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            for (dx, dy) in [(1i64, 0i64), (0, 1), (1, 1), (-1, 1)] {
                let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                    pairs.push((i, ny as usize * w + nx as usize, dx != 0 && dy != 0));
                }
            }
        }
    }
    let mean = pairs.iter().map(|&(a, b, _)| diff(a, b)).sum::<f64>() / pairs.len().max(1) as f64;
    let beta = 1.0 / (2.0 * mean.max(1.0));
    pairs
        .into_iter()
        .map(|(a, b, diagonal)| {
            let k = if diagonal {
                std::f64::consts::FRAC_1_SQRT_2
            } else {
                1.0
            };
            (a, b, gamma * k * (-beta * diff(a, b)).exp())
        })
        .collect()
}

/// Hints for a box: outside is background, inside undecided.
pub fn box_hints(w: usize, h: usize, rect: (usize, usize, usize, usize)) -> Vec<Hint> {
    let (x0, y0, bw, bh) = rect;
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let inside = x >= x0 && x < x0 + bw && y >= y0 && y < y0 + bh;
            if inside {
                Hint::Maybe
            } else {
                Hint::Background
            }
        })
        .collect()
}
