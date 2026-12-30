//! Painting an outline with a fill, a stroke or both: solid colours,
//! gradients and patterns, dashes, caps, joins and stroke alignment.

use tiny_skia::{
    FillRule, LineCap, LineJoin, Path, PathSegment, Pixmap, PixmapPaint, PremultipliedColorU8,
    Stroke, StrokeDash, Transform,
};

use super::coverage::lay;
use super::crisp::onto_pixels;
use super::scan::coverage;
use super::seam::{beside, join, within};
use super::{pixel_rect, plane_of};
use crate::color::Rgba8;
use crate::depth::Px;
use crate::doc::{self, StrokeAlign, StrokeStyle};
use crate::fill::{Fill, Pattern};
use crate::geom::IRect;
use crate::tile::Plane;

/// What to draw inside and along an outline.
pub struct Look<'a> {
    pub fill: Option<Rgba8>,
    /// A gradient or pattern in place of the fill colour.
    pub paint: Option<&'a Fill>,
    pub rule: FillRule,
    pub stroke: Option<StrokeStyle>,
    /// A gradient or pattern in place of the stroke's colour.
    pub stroke_paint: Option<&'a Fill>,
    /// Filled like the stroke: the heads of an arrow.
    pub heads: Option<&'a Path>,
    pub patterns: &'a [Pattern],
}

fn line_of(style: &StrokeStyle, width: f32) -> Stroke {
    let mut line = Stroke {
        width,
        line_cap: match style.cap {
            doc::LineCap::Butt => LineCap::Butt,
            doc::LineCap::Round => LineCap::Round,
            doc::LineCap::Square => LineCap::Square,
        },
        line_join: match style.join {
            doc::LineJoin::Miter => LineJoin::Miter,
            doc::LineJoin::Round => LineJoin::Round,
            doc::LineJoin::Bevel => LineJoin::Bevel,
        },
        ..Stroke::default()
    };
    if style.is_dashed() {
        let (dash, gap) = (style.dash[0] * style.width, style.dash[1] * style.width);
        line.dash = StrokeDash::new(vec![dash.max(0.01), gap.max(0.01)], 0.0);
    }
    line
}

/// True when every subpath ends in a close.
fn is_closed(path: &Path) -> bool {
    let (mut open, mut any) = (false, false);
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(_) => {
                if open {
                    return false;
                }
                open = true;
                any = true;
            }
            PathSegment::Close => open = false,
            _ => {}
        }
    }
    any && !open
}

fn scale_alpha(map: &mut Pixmap, factor: impl Fn(usize) -> f32) {
    for (i, p) in map.pixels_mut().iter_mut().enumerate() {
        let f = factor(i).clamp(0.0, 1.0);
        let q = |v: u8| (f32::from(v) * f).round() as u8;
        if let Some(n) =
            PremultipliedColorU8::from_rgba(q(p.red()), q(p.green()), q(p.blue()), q(p.alpha()))
        {
            *p = n;
        }
    }
}

impl Look<'_> {
    /// The boxes that the paint inside and the one of the stroke are laid out
    /// in.
    pub fn boxes(&self, path: &Path) -> (IRect, IRect) {
        let by = self.stroke.map_or(0.0, |s| s.width) / 2.0;
        let own = pixel_rect(path.bounds(), by);
        let heads = self.heads.map(|h| pixel_rect(h.bounds(), by));
        let around = heads.map_or(own, |h| own.union(h));
        (pixel_rect(path.bounds(), 0.0), around)
    }
}

/// Fills `path` on a picture that lies at `rect`.
fn ink(map: &mut Pixmap, rect: IRect, path: &Path, rule: FillRule, color: Rgba8) {
    lay(map, coverage(path, rect, rule, true), color);
}

/// How finely the outline of a line follows its curves.
const FINE: f32 = 8.0;

/// The outline of a line along `path`.
fn along(path: &Path, line: &Stroke) -> Option<Path> {
    match &line.dash {
        Some(dash) => path.dash(dash, FINE)?.stroke(line, FINE),
        None => path.stroke(line, FINE),
    }
}

/// The fill of `path`, laid out against its own bounds.
fn fill_with(map: &mut Pixmap, path: &Path, look: &Look, rect: IRect) {
    let Some(color) = look.fill else {
        return;
    };
    let colors = look
        .paint
        .filter(|f| !matches!(f, Fill::Solid(_)))
        .map(|f| f.render(look.patterns, rect, pixel_rect(path.bounds(), 0.0)));
    let Some(colors) = colors else {
        ink(map, rect, path, look.rule, color);
        return;
    };
    ink(map, rect, path, look.rule, [255; 4]);
    colour_in(map, &colors);
}

/// Gives what is drawn in white the colours of `ink`.
fn colour_in(map: &mut Pixmap, ink: &[Px]) {
    let alpha = |p: &PremultipliedColorU8| f32::from(p.alpha()) / 255.0;
    for (p, px) in map.pixels_mut().iter_mut().zip(ink) {
        let a = alpha(p);
        let c = |v: f32| (v.clamp(0.0, 1.0) * px[3] * a * 255.0).round() as u8;
        let out = (px[3] * a * 255.0).round() as u8;
        if let Some(n) = PremultipliedColorU8::from_rgba(c(px[0]), c(px[1]), c(px[2]), out) {
            *p = n;
        }
    }
}

/// The stroke of `path` and any arrowheads, in the stroke's colour.
fn draw_stroke(map: &mut Pixmap, path: &Path, look: &Look, style: &StrokeStyle, rect: IRect) {
    let align = if is_closed(path) {
        style.align
    } else {
        StrokeAlign::Centre
    };
    if align == StrokeAlign::Centre {
        let by = onto_pixels(path, style.width, Transform::identity());
        let line = line_of(style, style.width);
        let line = along(path, &line).and_then(|l| l.transform(by));
        if let Some(line) = line {
            ink(map, rect, &line, FillRule::Winding, style.color);
        }
    } else {
        // Draw twice as wide, then keep the half on the chosen side.
        if let Some(line) = along(path, &line_of(style, style.width * 2.0)) {
            ink(map, rect, &line, FillRule::Winding, style.color);
        }
        let cover = coverage(path, rect, look.rule, true);
        let keep_inside = align == StrokeAlign::Inside;
        scale_alpha(map, |i| {
            let inside = f32::from(cover[i]) / 255.0;
            if keep_inside { inside } else { 1.0 - inside }
        });
    }
    if let Some(heads) = look.heads {
        ink(map, rect, heads, FillRule::Winding, style.color);
    }
}

/// Draws `path`, already in layer coordinates, onto a transparent plane.
pub fn paint_look(path: &Path, look: &Look) -> Plane<Rgba8> {
    let spread = look.stroke.map_or(0.0, |s| s.width) * 2.0 + 2.0;
    // A level line has no height, and tiny-skia leaves such boxes out of joins.
    let with_heads = |by: f32| {
        let own = pixel_rect(path.bounds(), by);
        look.heads
            .map_or(own, |h| own.union(pixel_rect(h.bounds(), by)))
    };
    let rect = with_heads(spread);
    let Some(mut map) = Pixmap::new(rect.w.max(0) as u32, rect.h.max(0) as u32) else {
        return Plane::new([0; 4]);
    };
    fill_with(&mut map, path, look, rect);
    if let Some(style) = look.stroke.filter(|s| s.width > 0.0) {
        let ink = look
            .stroke_paint
            .filter(|f| !matches!(f, Fill::Solid(_)))
            .map(|f| f.render(look.patterns, rect, with_heads(style.width / 2.0)));
        let simple = ink.is_none() && (style.align == StrokeAlign::Centre || !is_closed(path));
        if simple {
            draw_stroke(&mut map, path, look, &style, rect);
        } else if let Some(mut band) = Pixmap::new(map.width(), map.height()) {
            let style = StrokeStyle {
                color: if ink.is_some() { [255; 4] } else { style.color },
                ..style
            };
            draw_stroke(&mut band, path, look, &style, rect);
            if let Some(ink) = ink {
                colour_in(&mut band, &ink);
            }
            let inside = style.align == StrokeAlign::Inside && is_closed(path);
            let outside = style.align == StrokeAlign::Outside && is_closed(path);
            let drawn = match (inside && look.fill.is_some(), outside) {
                (true, _) => join(&mut map, &band, within),
                (_, true) => join(&mut map, &band, beside),
                _ => false,
            };
            if !drawn {
                map.draw_pixmap(
                    0,
                    0,
                    band.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            }
        }
    }
    plane_of(&map, rect)
}

/// A plain fill and stroke, the way 0.1.0 drew them.
pub fn paint(
    path: &Path,
    fill: Option<(Rgba8, FillRule)>,
    stroke: Option<StrokeStyle>,
) -> Plane<Rgba8> {
    let look = Look {
        fill: fill.map(|f| f.0),
        paint: None,
        rule: fill.map_or(FillRule::Winding, |f| f.1),
        stroke,
        stroke_paint: None,
        heads: None,
        patterns: &[],
    };
    paint_look(path, &look)
}
