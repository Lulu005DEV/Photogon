//! Shape layers as shapes: outline, fill, stroke, and what kind of shape it
//! was drawn as.

use super::book::Book;
use super::desc::{Desc, Val};
use super::fills::{content, solid};
use super::out::Out;
use super::paths::{Inside, mask};
use super::{Block, Notes};
use crate::doc::{LineCap, LineJoin, ShapeKind, ShapeSpec, StrokeAlign, StrokeStyle};
use crate::fill::Fill;
use crate::geom::IRect;
use crate::vector::path_of_shape;

/// Whether the outline fills by which way its parts run, as letters do.
fn inside(kind: &ShapeKind) -> Inside {
    match kind {
        ShapeKind::Path { holes: false, .. } | ShapeKind::Custom { .. } => Inside::Winding,
        _ => Inside::EvenOdd,
    }
}

fn stroke(spec: &ShapeSpec, book: &mut Book) -> Desc {
    let plain = StrokeStyle {
        join: LineJoin::Miter,
        cap: LineCap::Butt,
        ..StrokeStyle::solid([0, 0, 0, 255], 1.0)
    };
    let s = spec.stroke.as_ref().unwrap_or(&plain);
    let cap = match s.cap {
        LineCap::Butt => "strokeStyleButtCap",
        LineCap::Round => "strokeStyleRoundCap",
        LineCap::Square => "strokeStyleSquareCap",
    };
    let join = match s.join {
        LineJoin::Miter => "strokeStyleMiterJoin",
        LineJoin::Round => "strokeStyleRoundJoin",
        LineJoin::Bevel => "strokeStyleBevelJoin",
    };
    let align = match s.align {
        StrokeAlign::Centre => "strokeStyleAlignCenter",
        StrokeAlign::Inside => "strokeStyleAlignInside",
        StrokeAlign::Outside => "strokeStyleAlignOutside",
    };
    let dash: &[f32] = if s.is_dashed() { &s.dash } else { &[] };
    let dash = dash.iter().map(|d| Val::Unit(b"#Nne", f64::from(*d)));
    let mut ink = match &spec.stroke_paint {
        Some(fill) => content(fill, book),
        None => (b"SoCo", solid(s.color)),
    };
    ink.1.class = match ink.0 {
        b"SoCo" => "solidColorLayer",
        b"GdFl" => "gradientLayer",
        _ => "patternLayer",
    }
    .into();
    Desc::new("strokeStyle")
        .with("strokeStyleVersion", Val::Int(2))
        .with("strokeEnabled", Val::Bool(spec.stroke.is_some()))
        .with("fillEnabled", Val::Bool(spec.fill.is_some()))
        .with("strokeStyleLineWidth", Val::px(s.width))
        .with("strokeStyleLineDashOffset", Val::Unit(b"#Pnt", 0.0))
        .with("strokeStyleMiterLimit", Val::Num(100.0))
        .with(
            "strokeStyleLineCapType",
            Val::pick("strokeStyleLineCapType", cap),
        )
        .with(
            "strokeStyleLineJoinType",
            Val::pick("strokeStyleLineJoinType", join),
        )
        .with(
            "strokeStyleLineAlignment",
            Val::pick("strokeStyleLineAlignment", align),
        )
        .with("strokeStyleScaleLock", Val::Bool(false))
        .with("strokeStyleStrokeAdjust", Val::Bool(false))
        .with("strokeStyleLineDashSet", Val::List(dash.collect()))
        .with("strokeStyleBlendMode", Val::pick("BlnM", "Nrml"))
        .with(
            "strokeStyleOpacity",
            Val::percent(f32::from(s.color[3]) / 2.55),
        )
        .with("strokeStyleContent", Val::Obj(ink.1))
        .with("strokeStyleResolution", Val::Num(72.0))
}

/// Rectangles, ellipses and lines stay easy to change in Photoshop.
fn live(spec: &ShapeSpec, offset: (i32, i32)) -> Option<Desc> {
    let radii = match &spec.kind {
        ShapeKind::Rectangle { radius } if *radius > 0.0 => Some([*radius; 4]),
        ShapeKind::RoundedRect { radii } => Some(*radii),
        ShapeKind::Rectangle { .. } | ShapeKind::Ellipse => None,
        _ => return None,
    };
    let number = match &spec.kind {
        ShapeKind::Ellipse => 5,
        _ if radii.is_some() => 2,
        _ => 1,
    };
    let (w, h) = (f64::from(spec.width), f64::from(spec.height));
    let [a, b, c, d, e, f] = spec.transform;
    let (e, f) = (e + f64::from(offset.0), f + f64::from(offset.1));
    // Only moved: the box says where it is. Otherwise a matrix does.
    let upright = [a, b, c, d] == [1.0, 0.0, 0.0, 1.0];
    let (x, y) = if upright { (e, f) } else { (0.0, 0.0) };
    let m = if upright {
        [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
    } else {
        [a, b, c, d, e, f]
    };
    let px = |v: f64| Val::Unit(b"#Pxl", v);
    let version = |class| Desc::new(class).with("unitValueQuadVersion", Val::Int(1));
    let bounds = version("unitRect")
        .with("Top ", px(y))
        .with("Left", px(x))
        .with("Btom", px(y + h))
        .with("Rght", px(x + w));
    let corner = |x: f64, y: f64| {
        let (x, y) = (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
        Val::point("Pnt ", x, y)
    };
    let corners = Desc::new("null")
        .with("rectangleCornerA", corner(x, y))
        .with("rectangleCornerB", corner(x + w, y))
        .with("rectangleCornerC", corner(x + w, y + h))
        .with("rectangleCornerD", corner(x, y + h));
    let keys = ["xx", "xy", "yx", "yy", "tx", "ty"];
    let turn = keys
        .iter()
        .zip(m)
        .fold(Desc::named("Trnf", "Transform"), |d, (k, v)| {
            d.with(k, Val::Num(v))
        });
    let rounded = radii.map(|[tl, tr, br, bl]| {
        let r = version("radii")
            .with("topRight", Val::px(tr))
            .with("topLeft", Val::px(tl))
            .with("bottomLeft", Val::px(bl))
            .with("bottomRight", Val::px(br));
        Val::Obj(r)
    });
    let own = Desc::new("null")
        .with("keyOriginType", Val::Int(number))
        .with("keyOriginResolution", Val::Num(72.0))
        .maybe("keyOriginRRectRadii", rounded)
        .with("keyOriginShapeBBox", Val::Obj(bounds))
        .with("keyOriginBoxCorners", Val::Obj(corners))
        .with("Trnf", Val::Obj(turn))
        .with("keyOriginIndex", Val::Int(0));
    Some(Desc::new("null").with("keyDescriptorList", Val::list([own])))
}

/// The blocks of a shape layer.
pub fn blocks(
    spec: &ShapeSpec,
    offset: (i32, i32),
    canvas: IRect,
    book: &mut Book,
    notes: &mut Notes,
) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let path = path_of_shape(spec, offset, "");
    let outline = mask(&path, canvas, inside(&spec.kind), false, false);
    if matches!(spec.kind, ShapeKind::Arrow { .. }) {
        notes.add("The arrowheads of a line are saved as its pixels only");
    }
    if let Some(d) = live(spec, offset) {
        let mut own = Out::default();
        own.u32(1);
        own.put(&d.block());
        out.push((*b"vogk", own.bytes));
    }
    let color = spec.fill.unwrap_or([0, 0, 0, 255]);
    if color[3] < 255 && spec.fill.is_some() {
        notes.add("A see-through fill color of a shape is saved solid");
    }
    let fill = spec.paint.clone().unwrap_or(Fill::Solid(color));
    let (key, d) = content(&fill, book);
    if spec.stroke.is_none() && spec.fill.is_some() {
        out.push((*b"vmsk", outline));
        out.push((*key, d.block()));
        return out;
    }
    // Newer than the plain blocks, which know no strokes.
    out.push((*b"vsms", outline));
    out.push((*b"vstk", stroke(spec, book).block()));
    let mut own = key.to_vec();
    own.extend(d.block());
    out.push((*b"vscg", own));
    out
}
