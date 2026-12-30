//! The pieces of an SVG file: numbers, colours, paths, strokes and the
//! embedded picture's text encoding.

use std::fmt::Write as _;

use tiny_skia::PathSegment;

use crate::doc::{Layer, ShapeSpec, StrokeStyle};
use crate::fill::Fill;
use crate::vector::shape_path;

/// Numbers with at most three decimals and no trailing zeros.
pub(super) fn num(v: f32) -> String {
    let text = format!("{v:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.to_string()
    }
}

pub(super) fn colour(c: [u8; 4], name: &str) -> String {
    let mut out = format!(" {name}=\"#{:02x}{:02x}{:02x}\"", c[0], c[1], c[2]);
    if c[3] < 255 {
        let _ = write!(out, " {name}-opacity=\"{}\"", num(f32::from(c[3]) / 255.0));
    }
    out
}

pub(super) fn path_data(spec: &ShapeSpec) -> Option<String> {
    let path = shape_path(spec)?;
    let mut d = String::new();
    for segment in path.segments() {
        let _ = match segment {
            PathSegment::MoveTo(p) => write!(d, "M{} {}", num(p.x), num(p.y)),
            PathSegment::LineTo(p) => write!(d, "L{} {}", num(p.x), num(p.y)),
            PathSegment::QuadTo(a, p) => {
                write!(d, "Q{} {} {} {}", num(a.x), num(a.y), num(p.x), num(p.y))
            }
            PathSegment::CubicTo(a, b, p) => write!(
                d,
                "C{} {} {} {} {} {}",
                num(a.x),
                num(a.y),
                num(b.x),
                num(b.y),
                num(p.x),
                num(p.y)
            ),
            PathSegment::Close => write!(d, "Z"),
        };
    }
    Some(d)
}

pub(super) fn stroke_attrs(stroke: &StrokeStyle, scale: f32) -> String {
    use crate::doc::{LineCap, LineJoin};
    let width = stroke.width * scale;
    let mut out = colour(stroke.color, "stroke");
    let _ = write!(out, " stroke-width=\"{}\"", num(width));
    let cap = match stroke.cap {
        LineCap::Butt => "butt",
        LineCap::Round => "round",
        LineCap::Square => "square",
    };
    let join = match stroke.join {
        LineJoin::Miter => "miter",
        LineJoin::Round => "round",
        LineJoin::Bevel => "bevel",
    };
    let _ = write!(out, " stroke-linecap=\"{cap}\" stroke-linejoin=\"{join}\"");
    if stroke.is_dashed() {
        let _ = write!(
            out,
            " stroke-dasharray=\"{} {}\"",
            num(stroke.dash[0] * width),
            num(stroke.dash[1] * width)
        );
    }
    out
}

pub(super) fn escape(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            c if c.is_control() => String::new(),
            c => c.to_string(),
        })
        .collect()
}

pub(super) fn shape_element(layer: &Layer, spec: &ShapeSpec) -> Option<String> {
    let d = path_data(spec)?;
    let [a, b, c, e, ..] = spec.transform;
    let scale = (a * e - b * c).abs().sqrt() as f32;
    let line = spec.is_line();
    let fill = match spec.fill.filter(|_| !line) {
        Some(c) => match spec.paint.as_ref() {
            Some(Fill::Solid(s)) => colour(*s, "fill"),
            _ => colour(c, "fill"),
        },
        None => " fill=\"none\"".to_string(),
    };
    let stroke = spec
        .stroke
        .map(|s| stroke_attrs(&s, scale))
        .unwrap_or_default();
    let mut out = format!("<path d=\"{d}\"{fill}{stroke}");
    if layer.props.opacity < 1.0 {
        let _ = write!(out, " opacity=\"{}\"", num(layer.props.opacity));
    }
    let (dx, dy) = layer.props.offset;
    if (dx, dy) != (0, 0) {
        let _ = write!(out, " transform=\"translate({dx} {dy})\"");
    }
    let _ = write!(out, "><title>{}</title></path>", escape(&layer.props.name));
    Some(out)
}

pub(super) fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(TABLE[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_known_answers() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn numbers_drop_noise() {
        assert_eq!(num(1.0), "1");
        assert_eq!(num(1.5), "1.5");
        assert_eq!(num(0.12345), "0.123");
        assert_eq!(num(-0.0001), "0");
    }

    #[test]
    fn names_are_escaped() {
        assert_eq!(escape("a<b&\"c\">"), "a&lt;b&amp;&quot;c&quot;&gt;");
    }
}
