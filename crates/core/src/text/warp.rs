//! Bending text into the warp shapes. Outlines are first cut into short
//! straight pieces, then every point is moved.

use kurbo::{BezPath, PathEl, Point, Rect, Shape, flatten};

use super::bend::Bend;
use super::faces::FaceName;
use super::layout::{Glyph, Layout, Line};
use super::outline::Part;
use crate::doc::TextWarp;

/// Longest straight piece after flattening, so that straight edges bend too.
const PIECE: f64 = 3.0;

/// The outline as short straight pieces.
pub fn polyline(path: &BezPath) -> BezPath {
    let mut out = BezPath::new();
    let (mut at, mut start) = (Point::ZERO, Point::ZERO);
    let line_to = |out: &mut BezPath, from: Point, to: Point| {
        let steps = (from.distance(to) / PIECE).ceil().max(1.0) as u32;
        for i in 1..=steps {
            out.line_to(from.lerp(to, f64::from(i) / f64::from(steps)));
        }
    };
    flatten(path.elements().iter().copied(), 0.05, |el| match el {
        PathEl::MoveTo(p) => {
            out.move_to(p);
            (at, start) = (p, p);
        }
        PathEl::LineTo(p) => {
            line_to(&mut out, at, p);
            at = p;
        }
        PathEl::ClosePath => {
            line_to(&mut out, at, start);
            out.close_path();
            at = start;
        }
        _ => {}
    });
    out
}

/// The box that is bent: from the first line's top to the last one's bottom.
/// A line is as high as an em around its capitals, and as deep as anything
/// in the font goes. That gives the boxes Photoshop writes into its files.
fn area(layout: &Layout) -> Option<Rect> {
    let sizes = |line: &Line, of: fn(&FaceName) -> f32| {
        let on_it = |g: &&Glyph| line.chars.contains(&g.chars.start);
        let all = layout.glyphs.iter().filter(on_it).map(|g| {
            let r = &layout.palette[g.style];
            r.face.as_ref().map_or(0.0, |f| of(&f.face)) * r.size
        });
        all.fold(0.0, f32::max)
    };
    let (first, last) = (layout.lines.first()?, layout.lines.last()?);
    let (mut x0, mut x1) = (f32::MAX, f32::MIN);
    for l in &layout.lines {
        (x0, x1) = (x0.min(l.x0), x1.max(l.x1));
    }
    let top = first.baseline - sizes(first, FaceName::top);
    let bottom = last.baseline + sizes(last, FaceName::bottom);
    let area = [x0, top, x1, bottom].map(f64::from);
    (x1 > x0 && bottom > top).then(|| Rect::new(area[0], area[1], area[2], area[3]))
}

/// Warps every part of a text.
pub fn apply(parts: &mut [Part], warp: &TextWarp, layout: &Layout) {
    let ink = || {
        let boxes = parts.iter().map(|p| p.path.bounding_box());
        boxes.reduce(|a, b| a.union(b))
    };
    let area = if layout.vertical { None } else { area(layout) };
    let Some(bend) = area.or_else(ink).and_then(|a| Bend::new(warp, a)) else {
        return;
    };
    for part in parts {
        let pieces = polyline(&part.path);
        let moved = pieces.elements().iter().map(|el| match *el {
            PathEl::MoveTo(p) => PathEl::MoveTo(bend.at(p)),
            PathEl::LineTo(p) => PathEl::LineTo(bend.at(p)),
            other => other,
        });
        part.path = BezPath::from_vec(moved.collect());
    }
}
