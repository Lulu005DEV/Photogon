//! Shape and fill layers from PSD, kept live: what they are filled with, and
//! for a shape its outline and stroke.

use ag_psd::descriptor::{Descriptor, DescriptorValue, parse_color};
use ag_psd::psd::{BooleanOperation, FillRule, KeyDescriptorItem, LayerAdditionalInfo};

use super::fx::Notes;
use super::patterns_in::Patterns;
use super::raw::RawLayer;
use super::settings::{choice, gradient, inner, number, numbers, pattern, versioned, yes};
use crate::doc::{IDENTITY, LineCap, LineJoin, PenPath, ShapeKind, ShapeSpec};
use crate::doc::{StrokeAlign, StrokeStyle};
use crate::fill::Fill;
use crate::paint::gradient::GradientShape;
use crate::vector::path_ops::kind_of;

/// What a fill layer or a shape is painted with, from its settings.
pub fn fill(n: &mut Notes, patterns: &Patterns, d: &Descriptor) -> Option<Fill> {
    if let Some(c) = inner(d, "Clr ") {
        let color = parse_color(c).ok();
        return Some(Fill::Solid(n.color(color.as_ref())));
    }
    if let Some(fill) = pattern(n, patterns, d, "Algn") {
        return Some(Fill::Pattern(fill));
    }
    let mut out = gradient(n, d)?;
    out.shape = match choice(d, "Type") {
        Some("Rdl ") => GradientShape::Radial,
        Some("Angl") => GradientShape::Angle,
        Some("Rflc") => GradientShape::Reflected,
        Some("Dmnd") => GradientShape::Diamond,
        _ => GradientShape::Linear,
    };
    // A setting left out is zero.
    out.angle = number(d, "Angl").unwrap_or(0.0) as f32;
    out.scale = number(d, "Scl ").unwrap_or(100.0).clamp(1.0, 1000.0) as f32;
    out.reverse = yes(d, "Rvrs") == Some(true);
    out.dither = yes(d, "Dthr") == Some(true);
    out.offset = inner(d, "Ofst").map_or((0.0, 0.0), |o| {
        let at = |k| number(o, k).unwrap_or(0.0) as f32;
        (at("Hrzn"), at("Vrtc"))
    });
    Some(Fill::Gradient(out))
}

/// The fill in a layer's own blocks, if it has one. A noise gradient of
/// another program would look different here, so its pixels are kept; `own`
/// files give it back as it was.
pub fn content(n: &mut Notes, patterns: &Patterns, record: &RawLayer, own: bool) -> Option<Fill> {
    let plain = [b"SoCo", b"GdFl", b"PtFl"];
    let block = plain.iter().find_map(|key| record.block(key));
    // A newer shape's fill begins with the key it would have had.
    let block = block.or_else(|| record.block(b"vscg")?.get(4..))?;
    let d = versioned(block)?;
    if !own && inner(&d, "Grad").and_then(|g| choice(g, "GrdF")) == Some("ClNs") {
        n.add("A noise gradient is kept as pixels");
        return None;
    }
    fill(n, patterns, &d)
}

/// A stroke's width in pixels. One in points goes by the stroke's own
/// resolution.
fn width(d: &Descriptor) -> f32 {
    let wide = number(d, "strokeStyleLineWidth").unwrap_or(1.0);
    let points = matches!(d.get("strokeStyleLineWidth"),
        Some(DescriptorValue::UnitDouble(v)) if v.units == "Points");
    let dpi = number(d, "strokeStyleResolution").unwrap_or(72.0);
    let wide = if points { wide * dpi / 72.0 } else { wide };
    wide.clamp(0.0, 10_000.0) as f32
}

/// Reads the stroke from its settings.
fn stroke(n: &mut Notes, patterns: &Patterns, d: &Descriptor, out: &mut ShapeSpec) {
    let ink = inner(d, "strokeStyleContent").and_then(|c| fill(n, patterns, c));
    let mut color = match &ink {
        Some(Fill::Solid(c)) => *c,
        Some(_) => [255; 4],
        None => [0, 0, 0, 255],
    };
    let opacity = number(d, "strokeStyleOpacity").unwrap_or(100.0) / 100.0;
    color[3] = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    let dashes = numbers(d, "strokeStyleLineDashSet");
    let dash = match dashes[..] {
        [] => [0.0; 2],
        // One number stands for both the dash and the gap.
        [only] => [only; 2],
        [dash, gap, ..] => [dash, gap],
    };
    if dashes.len() > 2 {
        n.add("A stroke keeps only the first dash and gap of its pattern");
    }
    out.stroke = Some(StrokeStyle {
        color,
        width: width(d),
        cap: match choice(d, "strokeStyleLineCapType") {
            Some("strokeStyleRoundCap") => LineCap::Round,
            Some("strokeStyleSquareCap") => LineCap::Square,
            _ => LineCap::Butt,
        },
        join: match choice(d, "strokeStyleLineJoinType") {
            Some("strokeStyleRoundJoin") => LineJoin::Round,
            Some("strokeStyleBevelJoin") => LineJoin::Bevel,
            _ => LineJoin::Miter,
        },
        align: match choice(d, "strokeStyleLineAlignment") {
            Some("strokeStyleAlignInside") => StrokeAlign::Inside,
            Some("strokeStyleAlignOutside") => StrokeAlign::Outside,
            _ => StrokeAlign::Centre,
        },
        dash,
    });
    out.stroke_paint = ink.filter(|f| !matches!(f, Fill::Solid(_)));
    if choice(d, "strokeStyleBlendMode").is_some_and(|m| !matches!(m, "Nrml" | "normal")) {
        n.add("The blend mode of a shape's stroke is not kept");
    }
}

/// A shape Photoshop still knows as a rectangle or an ellipse, so its corners
/// and size stay easy to change.
fn live(item: &KeyDescriptorItem) -> Option<(ShapeKind, [f64; 4], [f64; 6])> {
    if item.key_shape_invalidated == Some(true) {
        return None;
    }
    let b = item.key_origin_shape_bounding_box.as_ref()?;
    let rect = [b.left.value, b.top.value, b.right.value, b.bottom.value];
    let kind = match item.key_origin_type? as i32 {
        1 => ShapeKind::Rectangle { radius: 0.0 },
        2 => {
            let r = item.key_origin_r_rect_radii.as_ref()?;
            let radii = [r.top_left, r.top_right, r.bottom_right, r.bottom_left];
            let radii = radii.map(|r| r.value as f32);
            if radii.iter().all(|r| *r == radii[0]) {
                ShapeKind::Rectangle { radius: radii[0] }
            } else {
                ShapeKind::RoundedRect { radii }
            }
        }
        5 => ShapeKind::Ellipse,
        _ => return None,
    };
    let turn: [f64; 6] = match &item.transform {
        Some(t) => t.as_slice().try_into().ok()?,
        None => IDENTITY,
    };
    Some((kind, rect, turn))
}

/// Everything about a shape layer with this outline (in canvas coordinates).
pub fn shape(
    n: &mut Notes,
    patterns: &Patterns,
    info: &LayerAdditionalInfo,
    record: &RawLayer,
    content: Fill,
    path: &PenPath,
) -> ShapeSpec {
    let mut out = ShapeSpec {
        kind: kind_of(path),
        ..ShapeSpec::default()
    };
    let vector = info.vector_mask.as_ref();
    let parts = || vector.into_iter().flat_map(|v| &v.paths);
    if let ShapeKind::Path { holes, .. } = &mut out.kind {
        *holes = !parts().all(|p| p.fill_rule == FillRule::NonZero);
    }
    let own = info.vector_origination.as_ref();
    let single = own
        .map(|o| o.key_descriptor_list.as_slice())
        .filter(|_| path.subpaths.len() == 1);
    if let Some([item]) = single
        && let Some((kind, [left, top, right, bottom], m)) = live(item)
        && right > left
        && bottom > top
        && matches(&kind, [left, top, right, bottom], m, path)
    {
        out.kind = kind;
        (out.width, out.height) = ((right - left) as f32, (bottom - top) as f32);
        let [a, b, c, d, e, f] = m;
        out.transform = [a, b, c, d, a * left + c * top + e, b * left + d * top + f];
    }
    let style = record.block(b"vstk").and_then(versioned);
    if style
        .as_ref()
        .is_none_or(|s| yes(s, "fillEnabled") != Some(false))
    {
        match content {
            Fill::Solid(c) => out.fill = Some(c),
            other => {
                out.fill = Some([255; 4]);
                out.paint = Some(other);
            }
        }
    }
    // A shape that only cuts away, or only keeps what others drew, has no
    // outline of its own to draw along.
    let cuts = parts().all(|p| {
        matches!(
            p.operation,
            Some(BooleanOperation::Subtract | BooleanOperation::Intersect)
        )
    });
    if let Some(d) = style.filter(|s| !cuts && yes(s, "strokeEnabled") == Some(true)) {
        stroke(n, patterns, &d, &mut out);
    }
    out
}

/// Whether the live shape really is the outline the file draws. An outline
/// changed by an older program, say, no longer is.
fn matches(kind: &ShapeKind, rect: [f64; 4], m: [f64; 6], path: &PenPath) -> bool {
    let place = |x: f64, y: f64| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
    let corners = [
        place(rect[0], rect[1]),
        place(rect[2], rect[1]),
        place(rect[2], rect[3]),
        place(rect[0], rect[3]),
    ];
    // A turned ellipse's box is not its corners' box.
    let level = m[1] == 0.0 && m[2] == 0.0;
    if !level && matches!(kind, ShapeKind::Ellipse) {
        return true;
    }
    let (mut own, mut drawn) = ([f64::MAX, f64::MIN, f64::MAX, f64::MIN], [0.0; 4]);
    let grow = |b: &mut [f64; 4], (x, y): (f64, f64)| {
        *b = [b[0].min(x), b[1].max(x), b[2].min(y), b[3].max(y)];
    };
    corners.iter().for_each(|c| grow(&mut own, *c));
    drawn.copy_from_slice(&[f64::MAX, f64::MIN, f64::MAX, f64::MIN]);
    for a in path.subpaths.iter().flat_map(|s| &s.anchors) {
        grow(&mut drawn, (f64::from(a.point[0]), f64::from(a.point[1])));
    }
    own.iter().zip(drawn).all(|(a, b)| (a - b).abs() < 1.0)
}
