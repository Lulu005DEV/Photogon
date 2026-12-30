//! Moving outlines between the path types: shape commands, Pen paths and
//! kurbo paths.

use kurbo::{BezPath, PathEl, Point};

use tiny_skia::PathSegment;

use super::shape_path;
use crate::doc::{Anchor, PathCmd, PenPath, ShapeKind, ShapePart, ShapeSpec, SubPath};

fn pt(p: [f32; 2]) -> Point {
    Point::new(f64::from(p[0]), f64::from(p[1]))
}

fn xy(p: Point) -> [f32; 2] {
    [p.x as f32, p.y as f32]
}

/// An outline ready for drawing as a kurbo path.
pub fn bez_of_path(path: &tiny_skia::Path) -> BezPath {
    let at = |p: tiny_skia::Point| pt([p.x, p.y]);
    let mut out = BezPath::new();
    for s in path.segments() {
        match s {
            PathSegment::MoveTo(p) => out.move_to(at(p)),
            PathSegment::LineTo(p) => out.line_to(at(p)),
            PathSegment::QuadTo(c, p) => out.quad_to(at(c), at(p)),
            PathSegment::CubicTo(a, b, p) => out.curve_to(at(a), at(b), at(p)),
            PathSegment::Close => out.close_path(),
        }
    }
    out
}

pub fn bez_of(commands: &[PathCmd]) -> BezPath {
    let mut path = BezPath::new();
    for command in commands {
        match *command {
            PathCmd::Move(p) => path.move_to(pt(p)),
            PathCmd::Line(p) => path.line_to(pt(p)),
            PathCmd::Cubic(a, b, p) => path.curve_to(pt(a), pt(b), pt(p)),
            PathCmd::Close => path.close_path(),
        }
    }
    path
}

/// Quadratic curves (TrueType outlines) are raised to cubic ones, exactly.
pub fn commands_of(path: &BezPath) -> Vec<PathCmd> {
    let mut out = Vec::new();
    let mut at = Point::ZERO;
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => out.push(PathCmd::Move(xy(p))),
            PathEl::LineTo(p) => out.push(PathCmd::Line(xy(p))),
            PathEl::QuadTo(c, p) => {
                let (a, b) = (at + (c - at) * (2.0 / 3.0), p + (c - p) * (2.0 / 3.0));
                out.push(PathCmd::Cubic(xy(a), xy(b), xy(p)));
            }
            PathEl::CurveTo(a, b, p) => out.push(PathCmd::Cubic(xy(a), xy(b), xy(p))),
            PathEl::ClosePath => out.push(PathCmd::Close),
        }
        at = match *el {
            PathEl::MoveTo(p)
            | PathEl::LineTo(p)
            | PathEl::QuadTo(_, p)
            | PathEl::CurveTo(_, _, p) => p,
            PathEl::ClosePath => at,
        };
    }
    out
}

/// A Pen path with an anchor for each point of the commands.
pub fn pen_of(name: &str, commands: &[PathCmd]) -> PenPath {
    let mut subpaths: Vec<SubPath> = Vec::new();
    let open = |subs: &mut Vec<SubPath>, p| {
        subs.push(SubPath {
            anchors: vec![Anchor::corner(p)],
            closed: false,
            op: None,
        })
    };
    for command in commands {
        match *command {
            PathCmd::Move(p) => open(&mut subpaths, p),
            PathCmd::Line(p) => {
                if let Some(sub) = subpaths.last_mut() {
                    sub.anchors.push(Anchor::corner(p));
                }
            }
            PathCmd::Cubic(a, b, p) => {
                if let Some(sub) = subpaths.last_mut() {
                    if let Some(last) = sub.anchors.last_mut() {
                        last.after = a;
                    }
                    sub.anchors.push(Anchor {
                        point: p,
                        before: b,
                        after: p,
                    });
                }
            }
            PathCmd::Close => {
                if let Some(sub) = subpaths.last_mut() {
                    sub.closed = true;
                    let (first, last) = (sub.anchors.first().copied(), sub.anchors.last().copied());
                    if let (Some(first), Some(last)) = (first, last)
                        && sub.anchors.len() > 1
                        && first.point == last.point
                    {
                        sub.anchors[0].before = last.before;
                        sub.anchors.pop();
                    }
                }
            }
        }
    }
    for sub in &mut subpaths {
        // A lone point with a handle is written as a curve to itself.
        if let [a, b] = sub.anchors[..]
            && !sub.closed
            && a.point == b.point
        {
            sub.anchors.pop();
        }
    }
    PenPath {
        name: name.to_owned(),
        subpaths,
        ..PenPath::default()
    }
}

/// How far a handle sits from its anchor for a quarter of a circle.
const KAPPA: f32 = 0.552_284_8;

/// An ellipse as four smooth points, the way a person would draw it.
fn ellipse(w: f32, h: f32) -> Vec<PathCmd> {
    let (rx, ry) = (w / 2.0, h / 2.0);
    let at = |x: f32, y: f32| [rx + x * rx, ry + y * ry];
    let k = KAPPA;
    vec![
        PathCmd::Move(at(0.0, -1.0)),
        PathCmd::Cubic(at(k, -1.0), at(1.0, -k), at(1.0, 0.0)),
        PathCmd::Cubic(at(1.0, k), at(k, 1.0), at(0.0, 1.0)),
        PathCmd::Cubic(at(-k, 1.0), at(-1.0, k), at(-1.0, 0.0)),
        PathCmd::Cubic(at(-1.0, -k), at(-k, -1.0), at(0.0, -1.0)),
        PathCmd::Close,
    ]
}

/// Leaves out steps that go nowhere, such as the corners of a rectangle with
/// a radius of 0.
fn without_stops(commands: Vec<PathCmd>) -> Vec<PathCmd> {
    let mut at = [f32::NAN; 2];
    let mut out = commands;
    out.retain(|c| {
        let (to, moves) = match *c {
            PathCmd::Move(p) => (p, true),
            PathCmd::Line(p) => (p, p != at),
            PathCmd::Cubic(a, b, p) => (p, p != at || a != at || b != at),
            PathCmd::Close => return true,
        };
        at = to;
        moves
    });
    out
}

/// Every part of a combined shape as subpaths that keep its operation.
fn path_of_parts(spec: &ShapeSpec, parts: &[ShapePart], offset: (i32, i32), name: &str) -> PenPath {
    let mut all = PenPath {
        name: name.to_owned(),
        ..PenPath::default()
    };
    for part in parts {
        let map = kurbo::Affine::new(spec.transform) * kurbo::Affine::new(part.transform);
        let own = ShapeSpec {
            kind: part.kind.clone(),
            width: part.width,
            height: part.height,
            transform: map.as_coeffs(),
            ..ShapeSpec::default()
        };
        let mut one = path_of_shape(&own, offset, "");
        if let Some(first) = one.subpaths.first_mut() {
            first.op = Some(part.op);
        }
        all.subpaths.append(&mut one.subpaths);
    }
    all
}

/// The outline of a shape layer as a path of anchors, in canvas coordinates
/// for a layer moved by `offset`.
pub fn path_of_shape(spec: &ShapeSpec, offset: (i32, i32), name: &str) -> PenPath {
    if let ShapeKind::Combined { parts } = &spec.kind {
        return path_of_parts(spec, parts, offset, name);
    }
    let xy = |p: tiny_skia::Point| [p.x, p.y];
    let (commands, map) = match &spec.kind {
        ShapeKind::Ellipse => (
            ellipse(spec.width, spec.height),
            kurbo::Affine::new(spec.transform),
        ),
        // Points kept as they were drawn, a lone first one included.
        ShapeKind::Path { commands, .. } => (commands.clone(), kurbo::Affine::new(spec.transform)),
        _ => {
            let mut out = Vec::new();
            let mut at = [0.0; 2];
            for s in shape_path(spec).iter().flat_map(|p| p.segments()) {
                match s {
                    PathSegment::MoveTo(p) => out.push(PathCmd::Move(xy(p))),
                    PathSegment::LineTo(p) => out.push(PathCmd::Line(xy(p))),
                    PathSegment::QuadTo(c, p) => {
                        let (c, p) = (xy(c), xy(p));
                        let toward = |a: f32, c: f32| a + (c - a) * 2.0 / 3.0;
                        let before = [toward(at[0], c[0]), toward(at[1], c[1])];
                        let after = [toward(p[0], c[0]), toward(p[1], c[1])];
                        out.push(PathCmd::Cubic(before, after, p));
                    }
                    PathSegment::CubicTo(a, b, p) => {
                        out.push(PathCmd::Cubic(xy(a), xy(b), xy(p)));
                    }
                    PathSegment::Close => out.push(PathCmd::Close),
                }
                if let PathSegment::MoveTo(p)
                | PathSegment::LineTo(p)
                | PathSegment::QuadTo(_, p)
                | PathSegment::CubicTo(_, _, p) = s
                {
                    at = xy(p);
                }
            }
            (out, kurbo::Affine::IDENTITY)
        }
    };
    let commands = match &spec.kind {
        ShapeKind::Path { .. } => commands,
        _ => without_stops(commands),
    };
    let mut path = pen_of(name, &commands);
    let map = kurbo::Affine::translate((f64::from(offset.0), f64::from(offset.1))) * map;
    path.map(|p| {
        let q = map * pt(p);
        [q.x as f32, q.y as f32]
    });
    path
}
