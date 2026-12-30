//! Taking pixels apart that a selection cuts through. On the edge of an object
//! a pixel holds a little of it and a little of what is behind. Half of such a
//! pixel is not enough: the other half would still show the object where it
//! was. So the pixel is split into its two colors first, and each side of the
//! cut keeps only its own.

use rayon::prelude::*;

use super::bounds;
use crate::doc::{Document, Layer, LayerId, LayerKind};
use crate::filter::blur::box_blur;
use crate::geom::IRect;
use crate::paint::can_paint;
use crate::segment::rim::{both_sides, mix};
use crate::tile::{InkPx, Plane};

/// How far from a pixel both sides of the edge are looked for: first close by,
/// and then as far as an edge out of focus may go. A selection with a wider
/// edge than this is meant to be soft and is left as it is.
/// With each reach goes how far the selection may be off.
const REACHES: [(usize, f32); 2] = [(4, 0.25), (REACH, 0.1)];
const REACH: usize = 9;
/// A pixel is only taken apart if those this near on the cut can be too. In a
/// feathered selection one may look like a mix by chance, but not all.
const NEAR: usize = 3;
const WIDE: usize = REACH + NEAR;
/// How many pixels are worked on at once, across and down.
const BLOCK: i32 = 256;

/// Which side of the cut keeps its color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    /// What the selection takes.
    Taken,
    /// What stays.
    Left,
}

/// What became of the pixels in one block.
struct Block {
    rect: IRect,
    px: Vec<InkPx>,
    weights: Vec<u8>,
}

/// `doc` in which every pixel on the cut has only the color of one side, and
/// the selection says how much of the pixel was the object's. `None` if there
/// is nothing to take apart.
pub(crate) fn apart(doc: &Document, id: LayerId, side: Side) -> Option<Document> {
    let layer = doc.layer(id)?;
    let selection = doc.selection.as_ref()?;
    let whole = layer.is_background() || !layer.locks().transparency;
    let plain = whole && matches!(layer.props.kind, LayerKind::Raster);
    let area = bounds(doc)?.intersect(layer.pixel_bounds());
    if !plain || area.is_empty() {
        return None;
    }
    let (across, down) = ((area.w - 1) / BLOCK + 1, (area.h - 1) / BLOCK + 1);
    let blocks: Vec<Block> = (0..across * down)
        .into_par_iter()
        .filter_map(|n| {
            let (x, y) = (n % across * BLOCK, n / across * BLOCK);
            let rect = IRect::new(area.x + x, area.y + y, BLOCK, BLOCK).intersect(area);
            block(layer, selection, rect, side)
        })
        .collect();
    if blocks.is_empty() {
        return None;
    }
    let (mut out, mut plane) = (doc.clone(), selection.clone());
    let layer = out.layer_mut(id)?;
    for b in blocks {
        layer.write_whole(b.rect, &b.px);
        plane.write_rect(b.rect, &b.weights);
    }
    out.selection = Some(plane);
    Some(out)
}

fn is_cut(weight: u8) -> bool {
    (1..255).contains(&weight)
}

fn block(layer: &Layer, selection: &Plane<u8>, rect: IRect, side: Side) -> Option<Block> {
    let mut weights = selection.read_rect(rect);
    if !weights.iter().any(|w| is_cut(*w)) {
        return None;
    }
    let wide = rect.inflate(WIDE as i32);
    let around = Around {
        w: wide.w as usize,
        h: wide.h as usize,
        px: layer.read_whole(wide),
        weights: selection.read_rect(wide),
    };
    let looks = around.looks();
    let mut px = Vec::with_capacity(weights.len());
    let mut any = false;
    for (i, weight) in weights.iter_mut().enumerate() {
        let (x, y) = (i % rect.w as usize, i / rect.w as usize);
        let at = (y + WIDE) * around.w + x + WIDE;
        match &looks[at] {
            Look::Mixed(mixed) if around.holds(&looks, at) => {
                px.push(mixed.of(side, thick(around.px[at])));
                *weight = (mixed.share * 255.0).round() as u8;
                any = true;
            }
            _ => px.push(around.px[at]),
        }
    }
    any.then_some(Block { rect, px, weights })
}

/// What a pixel is to the cut.
enum Look {
    /// All in or all out.
    Whole,
    /// Both sides look the same there.
    Faint,
    /// Something else than a mix of both sides, about as the selection has it.
    Other,
    Mixed(Mixed),
}

/// The colors on both sides of the cut, and how much of the pixel is inside.
struct Mixed {
    front: InkPx,
    back: InkPx,
    share: f32,
}

impl Mixed {
    /// The pixel with the color of one side only. What the two colors do not
    /// explain is the picture's own grain and stays.
    fn of(&self, side: Side, here: InkPx) -> InkPx {
        let own = match side {
            Side::Taken => self.front,
            Side::Left => self.back,
        };
        let grain = |c: usize| here[c] - lerp(self.back[c], self.front[c], self.share);
        thin(std::array::from_fn(|c| own[c] + grain(c)), own[3])
    }
}

fn lerp(from: f32, to: f32, by: f32) -> f32 {
    from + (to - from) * by
}

/// The pixels of a block and those around it.
struct Around {
    w: usize,
    h: usize,
    px: Vec<InkPx>,
    weights: Vec<u8>,
}

impl Around {
    /// The pixels that have pixels with this weight within reach.
    fn near(&self, weight: u8) -> Vec<bool> {
        let there = |w: &u8| f32::from(u8::from(*w == weight));
        let mut found: Vec<f32> = self.weights.iter().map(there).collect();
        box_blur(&mut found, self.w, self.h, REACH);
        // One in the whole square is more than this.
        found.iter().map(|v| *v > 1e-3).collect()
    }

    fn looks(&self) -> Vec<Look> {
        let (full, none) = (self.near(255), self.near(0));
        let one = |i: usize| match is_cut(self.weights[i]) {
            true if full[i] && none[i] => self.look(i),
            true => Look::Other,
            false => Look::Whole,
        };
        (0..self.px.len()).map(one).collect()
    }

    fn look(&self, at: usize) -> Look {
        let weigh = |j: usize| match self.weights[j] {
            255 => (true, 1.0),
            0 => (false, 1.0),
            _ => (false, 0.0),
        };
        let px = |j: usize| thick(self.px[j]);
        let sides = |(reach, off)| {
            let (front, back) = both_sides(px, weigh, (self.w, self.h), at, reach)?;
            Some((front, back, off))
        };
        let Some((front, back, off)) = REACHES.into_iter().find_map(sides) else {
            return Look::Other;
        };
        let mix = mix(&px(at), &front, &back);
        let share = mix.share;
        let away = (share - f32::from(self.weights[at]) / 255.0).abs();
        let inside = (0.03..0.97).contains(&share);
        match away < 0.06 || inside && away < off {
            _ if mix.is_faint() => Look::Faint,
            true if !mix.is_other() => Look::Mixed(Mixed { front, back, share }),
            _ => Look::Other,
        }
    }

    /// Whether most of the cut near a pixel is a mix too.
    fn holds(&self, looks: &[Look], at: usize) -> bool {
        let (x, y) = (at % self.w, at / self.w);
        let (mut other, mut fit) = (0, 0);
        for v in y - NEAR..=y + NEAR {
            for look in &looks[v * self.w + x - NEAR..=v * self.w + x + NEAR] {
                other += usize::from(matches!(look, Look::Other));
                fit += usize::from(matches!(look, Look::Mixed(_)));
            }
        }
        fit >= other * 3
    }
}

/// Every number times the coverage, so that clear pixels have no color.
fn thick([a, b, c, cover, k]: InkPx) -> InkPx {
    [a * cover, b * cover, c * cover, cover, k * cover]
}

/// And back, with the coverage of that side.
fn thin([a, b, c, _, k]: InkPx, cover: f32) -> InkPx {
    if cover < 0.004 {
        return [0.0; 5];
    }
    let one = |v: f32| (v / cover).max(0.0);
    [one(a), one(b), one(c), cover, one(k)]
}

/// Does `work`, which paints over what is chosen, with every pixel on the cut
/// holding only what is outside of it. The selection is the same afterwards.
pub(crate) fn over_what_is_left<R>(
    doc: &mut Document,
    id: LayerId,
    work: impl FnOnce(&mut Document) -> R,
) -> R {
    let chosen = doc.selection.clone();
    if can_paint(doc, id)
        && let Some(left) = apart(doc, id, Side::Left)
    {
        *doc = left;
    }
    let done = work(doc);
    doc.selection = chosen;
    done
}
