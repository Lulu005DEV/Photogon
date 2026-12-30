//! Paths whose parts are added to, cut out of or crossed with each other,
//! and shape layers made from them.

use tiny_skia::{Path, PathBuilder};

use super::combine::combined_path;
use super::commands_into;
use crate::doc::{
    CombineOp, Document, IDENTITY, LayerId, LayerKind, PenPath, ShapeKind, ShapePart,
};

/// The parts of a path, each with the subpaths that belong to it.
pub fn parts_of(path: &PenPath) -> Vec<ShapePart> {
    let mut starts: Vec<usize> = (0..path.subpaths.len())
        .filter(|&i| i == 0 || path.subpaths[i].op.is_some())
        .collect();
    starts.push(path.subpaths.len());
    starts
        .windows(2)
        .map(|w| ShapePart {
            op: match w[0] {
                0 => CombineOp::Add,
                i => path.subpaths[i].op.unwrap_or_default(),
            },
            kind: ShapeKind::Path {
                commands: PenPath::commands_for_shape(&path.subpaths[w[0]..w[1]]),
                holes: true,
            },
            width: 0.0,
            height: 0.0,
            transform: IDENTITY,
        })
        .collect()
}

/// The shape a path describes.
pub fn kind_of(path: &PenPath) -> ShapeKind {
    if path.has_ops() {
        ShapeKind::Combined {
            parts: parts_of(path),
        }
    } else {
        ShapeKind::Path {
            commands: PenPath::commands_for_shape(&path.subpaths),
            holes: true,
        }
    }
}

/// The outline a path encloses, its parts combined.
pub fn outline(path: &PenPath) -> Option<Path> {
    if path.has_ops() {
        return combined_path(&parts_of(path));
    }
    let mut b = PathBuilder::new();
    commands_into(&mut b, &path.commands(), 1.0, 1.0);
    b.finish()
}

/// Gives shape layer `id` the outline `path`, in canvas coordinates. Its
/// fill and stroke stay.
pub fn set_shape_path(doc: &mut Document, id: LayerId, mut path: PenPath) -> bool {
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    let (dx, dy) = layer.props.offset;
    let LayerKind::Shape(spec) = &mut layer.props.kind else {
        return false;
    };
    path.map(|p| [p[0] - dx as f32, p[1] - dy as f32]);
    let letters = matches!(spec.kind, ShapeKind::Path { holes: false, .. });
    spec.kind = kind_of(&path);
    if let ShapeKind::Path { holes, .. } = &mut spec.kind {
        *holes = !letters;
    }
    (spec.width, spec.height, spec.transform) = (0.0, 0.0, IDENTITY);
    doc.redraw_shape(id);
    true
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::doc::{Anchor, SubPath};

    fn square(x: f32, y: f32, side: f32, op: Option<CombineOp>) -> SubPath {
        let at = [[x, y], [x + side, y], [x + side, y + side], [x, y + side]];
        SubPath {
            anchors: at.map(Anchor::corner).to_vec(),
            closed: true,
            op,
        }
    }

    #[test]
    fn a_part_can_be_cut_out() {
        let mut path = PenPath {
            subpaths: vec![square(0.0, 0.0, 100.0, None)],
            ..PenPath::default()
        };
        assert!(matches!(kind_of(&path), ShapeKind::Path { .. }));
        path.subpaths
            .push(square(50.0, 0.0, 100.0, Some(CombineOp::Subtract)));
        assert!(path.has_ops());
        let b = outline(&path).unwrap().bounds();
        assert_eq!((b.left(), b.right()), (0.0, 50.0));
        // A subpath with no operation of its own goes with the one before.
        path.subpaths.push(square(60.0, 10.0, 10.0, None));
        assert_eq!(parts_of(&path).len(), 2);
    }
}
