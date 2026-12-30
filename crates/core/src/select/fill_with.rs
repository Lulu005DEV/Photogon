//! Edit > Fill and Edit > Stroke: paint the selection, or a band along its
//! edge, with a colour, a pattern or an earlier state, in a blend mode.

use super::apart::over_what_is_left;
use super::bounds;
use crate::blend::BlendMode;
use crate::color::{Rgba8, to_f32};
use crate::depth::Px;
use crate::doc::{Document, Layer, LayerId};
use crate::fill::Pattern;
use crate::filter::distance::distance_to;
use crate::geom::IRect;
use crate::paint::{can_paint, selection_weights};

/// What to paint with.
pub enum Paint<'a> {
    Colour(Rgba8),
    /// Tiled from the canvas origin.
    Pattern(&'a Pattern),
    /// The same layer as it is in another state of the document.
    State(&'a Layer),
}

impl Paint<'_> {
    /// The paint's pixels over `rect`, row by row.
    fn block(&self, doc: &Document, rect: IRect) -> Vec<Px> {
        let own = doc.own();
        match self {
            Self::Colour(c) => vec![own.color(*c); rect.area()],
            Self::Pattern(p) => {
                let (w, h) = (p.w as i32, p.h as i32);
                let px = (rect.y..rect.bottom())
                    .flat_map(|y| (rect.x..rect.right()).map(move |x| (x, y)))
                    .map(|(x, y)| {
                        to_f32(p.pixels[(y.rem_euclid(h) * w + x.rem_euclid(w)) as usize])
                    });
                own.colors(px.collect())
            }
            Self::State(layer) => {
                let (dx, dy) = layer.props.offset;
                let there = rect.translate(-dx, -dy);
                // A state from before the mode or depth changed.
                if layer.pixels.store().make != doc.store_whole().make {
                    return own.colors(own.look(&layer.pixels, there));
                }
                layer.pixels.read_on(doc.info.sheet, there)
            }
        }
    }

    /// An earlier state brings back what was there, transparency included.
    fn restores(&self) -> bool {
        matches!(self, Self::State(_))
    }
}

/// `amount` of the way from `now` back to `then`, in premultiplied terms.
fn restore(now: Px, then: Px, amount: f32) -> Px {
    let a = now[3] + (then[3] - now[3]) * amount;
    if a <= 0.0 {
        return [0.0; 4];
    }
    let mix = |i: usize| (now[i] * now[3] + (then[i] * then[3] - now[i] * now[3]) * amount) / a;
    [mix(0), mix(1), mix(2), a]
}

/// How the paint goes on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub mode: BlendMode,
    /// 0.0 to 1.0.
    pub opacity: f32,
    /// Leaves every pixel's transparency as it was.
    pub preserve: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            mode: BlendMode::Normal,
            opacity: 1.0,
            preserve: false,
        }
    }
}

/// Paints `paint` onto layer `id` over `rect`, `coverage` saying how much of
/// each pixel (0 to 255) is painted.
fn lay(
    doc: &mut Document,
    id: LayerId,
    rect: IRect,
    coverage: &[u8],
    paint: &Paint,
    style: Style,
) -> bool {
    if rect.is_empty() || !can_paint(doc, id) {
        return false;
    }
    doc.on_sheets(|doc| lay_sheet(doc, id, rect, coverage, paint, style))
}

fn lay_sheet(
    doc: &mut Document,
    id: LayerId,
    rect: IRect,
    coverage: &[u8],
    paint: &Paint,
    style: Style,
) -> bool {
    let (sources, over) = (paint.block(doc, rect), doc.lay());
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    let preserve = style.preserve || layer.locks().transparency;
    let mut pixels = layer.read_canvas(rect);
    for ((p, &c), &source) in pixels.iter_mut().zip(coverage).zip(&sources) {
        let amount = f32::from(c) / 255.0 * style.opacity;
        if amount <= 0.0 {
            continue;
        }
        let out = if paint.restores() && style.mode == BlendMode::Normal {
            restore(*p, source, amount)
        } else {
            let mut source = source;
            source[3] *= amount;
            over(*p, source, style.mode)
        };
        *p = if preserve {
            [out[0], out[1], out[2], p[3]]
        } else {
            out
        };
    }
    layer.write_painted(rect, &pixels);
    true
}

/// Edit > Fill: the selection, or the whole canvas without one.
pub fn fill(doc: &mut Document, id: LayerId, paint: &Paint, style: Style) -> bool {
    let canvas = doc.canvas();
    let rect = bounds(doc).map_or(canvas, |r| r.intersect(canvas));
    let work = |doc: &mut Document| {
        let coverage = selection_weights(doc, rect);
        lay(doc, id, rect, &coverage, paint, style)
    };
    if matches!(paint, Paint::Colour([_, _, _, 255])) && style == Style::default() {
        return over_what_is_left(doc, id, work);
    }
    work(doc)
}

/// Where Edit > Stroke draws, relative to the selection's edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Inside,
    Center,
    Outside,
}

/// How much of each pixel of `rect` lies within the band of `width` pixels
/// along the selection's edge (its 50% line).
fn band(doc: &Document, rect: IRect, width: f32, location: Location) -> Vec<u8> {
    let selected: Vec<bool> = selection_weights(doc, rect)
        .iter()
        .map(|&w| w >= 128)
        .collect();
    let outside: Vec<bool> = selected.iter().map(|s| !s).collect();
    let (w, h) = (rect.w as usize, rect.h as usize);
    let to_outside = distance_to(&outside, w, h);
    let to_inside = distance_to(&selected, w, h);
    // How much of a pixel whose centre is `depth` from the edge lies within
    // `limit` of it.
    let reach =
        |depth: f32, limit: f32| ((limit - depth + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
    (0..w * h)
        .map(|i| {
            // Pixel centres sit half a pixel from the edge between them.
            let inner = selected[i];
            let depth = if inner { to_outside[i] } else { to_inside[i] } - 0.5;
            match (location, inner) {
                (Location::Inside, true) | (Location::Outside, false) => reach(depth, width),
                (Location::Center, _) => reach(depth, width / 2.0),
                _ => 0,
            }
        })
        .collect()
}

/// Edit > Stroke: a band `width` pixels wide along the selection's edge,
/// kept on the canvas. Needs a selection.
pub fn stroke(
    doc: &mut Document,
    id: LayerId,
    colour: Rgba8,
    width: f32,
    location: Location,
    style: Style,
) -> bool {
    let Some(area) = bounds(doc) else {
        return false;
    };
    let margin = width.ceil() as i32 + 2;
    let window = area.inflate(margin);
    let coverage = band(doc, window, width.max(1.0), location);
    let canvas = doc.canvas();
    let rect = window.intersect(canvas);
    let w = window.w as usize;
    let kept: Vec<u8> = (rect.y..rect.bottom())
        .flat_map(|y| {
            let row = (y - window.y) as usize * w;
            (rect.x..rect.right()).map(move |x| row + (x - window.x) as usize)
        })
        .map(|i| coverage[i])
        .collect();
    lay(doc, id, rect, &kept, &Paint::Colour(colour), style)
}

/// Edit > Fade: layer `id` goes `opacity` of the way from how it is in `before`
/// to how it is in `after` in Normal mode, or `after` is laid at `opacity`
/// over `before` in another mode, over `rect` in canvas coordinates.
pub fn fade(
    doc: &mut Document,
    id: LayerId,
    (before, after): (&Layer, &Layer),
    rect: IRect,
    (opacity, mode): (f32, BlendMode),
) {
    doc.on_sheets(|doc| {
        let (sheet, over) = (doc.info.sheet, doc.lay());
        let read = |l: &Layer| {
            let (dx, dy) = l.props.offset;
            l.pixels.read_on(sheet, rect.translate(-dx, -dy))
        };
        let mixed: Vec<Px> = read(before)
            .into_iter()
            .zip(read(after))
            .map(|(o, n)| {
                if mode == BlendMode::Normal {
                    restore(o, n, opacity)
                } else {
                    over(o, [n[0], n[1], n[2], n[3] * opacity], mode)
                }
            })
            .collect();
        if let Some(layer) = doc.layer_mut(id) {
            layer.write_canvas(rect, &mixed);
        }
    });
}
