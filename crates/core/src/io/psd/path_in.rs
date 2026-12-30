//! Paths from PSD files: vector masks, shapes and the saved paths all hold
//! the same records.

use ag_psd::additional_info::vector_keys::read_vector_mask;
use ag_psd::psd::{BezierKnot, BezierPath, BooleanOperation, LayerVectorMask};
use ag_psd::reader::PsdReader;

use crate::doc::{Anchor, CombineOp, PenPath, SubPath};

/// Knot positions are fractions of the canvas; `size` makes pixels of them.
fn anchor(knot: &BezierKnot, size: (f32, f32)) -> Option<Anchor> {
    let p = |i: usize| -> Option<[f32; 2]> {
        let (x, y) = (*knot.points.get(i)?, *knot.points.get(i + 1)?);
        // The file's fractions are a hair off whole pixels.
        let near = |v: f64, size: f32| ((v * f64::from(size) * 4096.0).round() / 4096.0) as f32;
        Some([near(x, size.0), near(y, size.1)])
    };
    Some(Anchor {
        before: p(0)?,
        point: p(2)?,
        after: p(4)?,
    })
}

fn op_of(op: BooleanOperation) -> CombineOp {
    match op {
        BooleanOperation::Combine => CombineOp::Add,
        BooleanOperation::Subtract => CombineOp::Subtract,
        BooleanOperation::Intersect => CombineOp::Intersect,
        BooleanOperation::Exclude => CombineOp::Exclude,
    }
}

/// Everything on the canvas, for a path that begins by cutting away.
fn whole(size: (f32, f32)) -> SubPath {
    let corners = [[0.0, 0.0], [size.0, 0.0], [size.0, size.1], [0.0, size.1]];
    SubPath {
        anchors: corners.map(Anchor::corner).to_vec(),
        closed: true,
        op: None,
    }
}

fn subpath(path: &BezierPath, size: (f32, f32)) -> Option<SubPath> {
    let anchors: Option<Vec<Anchor>> = path.knots.iter().map(|k| anchor(k, size)).collect();
    Some(SubPath {
        anchors: anchors?,
        closed: !path.open,
        // A part without an operation belongs to the one before it, where an
        // overlap is a hole.
        op: path.operation.map(op_of),
    })
}

/// The path with each part's operation. `None` if a record makes no sense.
pub fn path(vector: &LayerVectorMask, size: (f32, f32)) -> Option<PenPath> {
    let mut subpaths: Vec<SubPath> = Vec::new();
    for own in &vector.paths {
        subpaths.push(subpath(own, size)?);
    }
    if let Some(first) = subpaths.first_mut() {
        let cuts = matches!(first.op, Some(CombineOp::Subtract | CombineOp::Intersect));
        if cuts {
            subpaths.insert(0, whole(size));
        } else {
            first.op = None;
        }
    }
    let mut path = PenPath {
        name: String::new(),
        subpaths,
        ..PenPath::default()
    };
    simplify(&mut path);
    Some(path)
}

/// The box around a part, for telling whether parts overlap.
fn reach(sub: &SubPath) -> [f32; 4] {
    let points = sub
        .anchors
        .iter()
        .flat_map(|a| [a.point, a.before, a.after]);
    points.fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| {
        [
            b[0].min(p[0]),
            b[1].min(p[1]),
            b[2].max(p[0]),
            b[3].max(p[1]),
        ]
    })
}

/// Parts added side by side, touching nothing, need no operation; without one
/// the outline keeps its curves.
fn simplify(path: &mut PenPath) {
    let boxes: Vec<[f32; 4]> = path.subpaths.iter().map(reach).collect();
    let apart =
        |a: &[f32; 4], b: &[f32; 4]| a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1];
    let plain = path
        .subpaths
        .iter()
        .enumerate()
        .skip(1)
        .all(|(i, sub)| match sub.op {
            Some(CombineOp::Add) => boxes[..i].iter().all(|b| apart(b, &boxes[i])),
            Some(CombineOp::Exclude) | None => true,
            Some(_) => false,
        });
    if plain {
        path.subpaths.iter_mut().for_each(|s| s.op = None);
    }
}

/// The path in one of the file's path resources.
pub fn saved(name: &str, data: &[u8], size: (f32, f32), work: bool) -> Option<PenPath> {
    let mut reader = PsdReader::new(data, None, None);
    let mut vector = LayerVectorMask::default();
    read_vector_mask(&mut reader, &mut vector, 1.0, 1.0, data.len()).ok()?;
    let mut out = path(&vector, size)?;
    out.name = name.to_owned();
    out.work = work;
    (!out.subpaths.is_empty()).then_some(out)
}
