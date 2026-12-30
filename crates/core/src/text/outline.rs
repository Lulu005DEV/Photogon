//! Glyph outlines of a laid-out text, as paths in layout space.

use cosmic_text::{Command, FontSystem, SwashCache};
use kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape};
use tiny_skia::PathBuilder;

use super::along::Along;
use super::embolden::{embolden, slant};
use super::layout::Layout;
use crate::color::Rgba8;

/// Everything drawn in one colour.
pub struct Part {
    pub color: Rgba8,
    pub path: BezPath,
}

/// Font outlines have y pointing up; layers have it pointing down.
pub(super) fn glyph_path(commands: &[Command]) -> BezPath {
    let at = |x: f32, y: f32| Point::new(f64::from(x), -f64::from(y));
    let mut path = BezPath::new();
    for command in commands {
        match *command {
            Command::MoveTo(p) => path.move_to(at(p.x, p.y)),
            Command::LineTo(p) => path.line_to(at(p.x, p.y)),
            Command::QuadTo(c, p) => path.quad_to(at(c.x, c.y), at(p.x, p.y)),
            Command::CurveTo(a, b, p) => path.curve_to(at(a.x, a.y), at(b.x, b.y), at(p.x, p.y)),
            Command::Close => path.close_path(),
        }
    }
    path
}

fn add(parts: &mut Vec<Part>, color: Rgba8, path: &BezPath) {
    let at = parts
        .iter()
        .position(|p| p.color == color)
        .unwrap_or_else(|| {
            parts.push(Part {
                color,
                path: BezPath::new(),
            });
            parts.len() - 1
        });
    parts[at].path.extend(path.elements().iter().copied());
}

/// One path per colour. With a path to follow (and where the text starts on
/// it), every glyph is turned to lie along it; glyphs past its ends are left
/// out, and underline and strikethrough are not drawn.
pub fn parts(
    system: &mut FontSystem,
    cache: &mut SwashCache,
    layout: &Layout,
    along: Option<&Along>,
    skip: &[usize],
) -> Vec<Part> {
    let mut parts = Vec::new();
    for (i, glyph) in layout.glyphs.iter().enumerate() {
        if skip.binary_search(&i).is_ok() {
            continue;
        }
        let Some(commands) = cache.get_outline_commands(system, glyph.key) else {
            continue;
        };
        let mut path = glyph_path(commands);
        let style = &layout.palette[glyph.style];
        if let Some(face) = &style.face {
            if face.faux_bold {
                path = embolden(&path, f64::from(style.size));
            }
            if face.faux_italic {
                slant(&mut path);
            }
        }
        let mut scale = Affine::scale_non_uniform(f64::from(glyph.sx), f64::from(glyph.sy));
        if glyph.lying {
            scale = Affine::rotate(std::f64::consts::FRAC_PI_2) * scale;
        }
        let at = match along {
            Some(along) => match along.place(glyph) {
                Some(map) => map * scale,
                None => continue,
            },
            None => Affine::translate((f64::from(glyph.x), f64::from(glyph.y))) * scale,
        };
        path.apply_affine(at);
        add(&mut parts, style.color, &path);
    }
    let bars: &[_] = if along.is_some() { &[] } else { &layout.bars };
    for bar in bars {
        let rect = Rect::new(
            f64::from(bar.x0),
            f64::from(bar.y - bar.h / 2.0),
            f64::from(bar.x1),
            f64::from(bar.y + bar.h / 2.0),
        );
        add(
            &mut parts,
            layout.palette[bar.style].color,
            &rect.to_path(0.1),
        );
    }
    parts
}

pub fn to_skia_path(path: &BezPath) -> Option<tiny_skia::Path> {
    let mut b = PathBuilder::new();
    let f = |p: Point| (p.x as f32, p.y as f32);
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => b.move_to(f(p).0, f(p).1),
            PathEl::LineTo(p) => b.line_to(f(p).0, f(p).1),
            PathEl::QuadTo(c, p) => b.quad_to(f(c).0, f(c).1, f(p).0, f(p).1),
            PathEl::CurveTo(a, c, p) => b.cubic_to(f(a).0, f(a).1, f(c).0, f(c).1, f(p).0, f(p).1),
            PathEl::ClosePath => b.close(),
        }
    }
    b.finish()
}
