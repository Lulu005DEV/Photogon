//! Paths drawn with the Pen tool, in canvas coordinates.

use serde::{Deserialize, Serialize};

use super::{CombineOp, PathCmd};

pub type Point = [f32; 2];

/// A point on a path with the Bézier handles on either side of it. A handle
/// that equals the point is absent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    pub point: Point,
    pub before: Point,
    pub after: Point,
}

impl Anchor {
    pub fn corner(point: Point) -> Self {
        Self {
            point,
            before: point,
            after: point,
        }
    }

    /// Moves the anchor and its handles together.
    pub fn move_to(&mut self, to: Point) {
        let (dx, dy) = (to[0] - self.point[0], to[1] - self.point[1]);
        for p in [&mut self.point, &mut self.before, &mut self.after] {
            *p = [p[0] + dx, p[1] + dy];
        }
    }

    /// Places the outgoing handle and mirrors it for a smooth point.
    pub fn pull(&mut self, to: Point) {
        self.after = to;
        self.before = [2.0 * self.point[0] - to[0], 2.0 * self.point[1] - to[1]];
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SubPath {
    pub anchors: Vec<Anchor>,
    pub closed: bool,
    /// How it meets the subpaths before it. `None` makes it one piece with
    /// them: a hole, say.
    #[serde(default)]
    pub op: Option<CombineOp>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PenPath {
    pub name: String,
    pub subpaths: Vec<SubPath>,
    /// The Work Path: drawn without a path being chosen, and replaced by the
    /// next one unless it is saved.
    #[serde(default)]
    pub work: bool,
    /// The path that layout programs cut the picture out by, and how far its
    /// curves may be off, in device pixels; 0 leaves that to them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clipping: Option<f32>,
}

impl PenPath {
    pub fn is_empty(&self) -> bool {
        self.subpaths.iter().all(|s| s.anchors.len() < 2)
    }

    /// Whether parts are combined in some other way than lying over each other.
    pub fn has_ops(&self) -> bool {
        self.subpaths.iter().skip(1).any(|s| s.op.is_some())
    }

    /// Every point and handle passed through `map`.
    pub fn map(&mut self, map: impl Fn(Point) -> Point) {
        for anchor in self.subpaths.iter_mut().flat_map(|s| &mut s.anchors) {
            anchor.point = map(anchor.point);
            anchor.before = map(anchor.before);
            anchor.after = map(anchor.after);
        }
    }

    /// The drawing commands, shared with shape layers.
    pub fn commands(&self) -> Vec<PathCmd> {
        Self::commands_for(&self.subpaths)
    }

    /// The drawing commands of some of a path's subpaths.
    pub fn commands_for(subpaths: &[SubPath]) -> Vec<PathCmd> {
        Self::written(subpaths, false)
    }

    /// The same with subpaths of a single point, as a shape that is still
    /// being drawn has them. A handle on the point is kept as a curve that
    /// goes nowhere; see `vector::pen_of`.
    pub fn commands_for_shape(subpaths: &[SubPath]) -> Vec<PathCmd> {
        Self::written(subpaths, true)
    }

    fn written(subpaths: &[SubPath], single: bool) -> Vec<PathCmd> {
        let mut out = Vec::new();
        for sub in subpaths {
            let Some(first) = sub.anchors.first() else {
                continue;
            };
            if sub.anchors.len() < 2 {
                if single {
                    out.push(PathCmd::Move(first.point));
                    if first.after != first.point {
                        out.push(PathCmd::Cubic(first.after, first.point, first.point));
                    }
                }
                continue;
            }
            out.push(PathCmd::Move(first.point));
            let segment = |a: &Anchor, b: &Anchor| {
                if a.after == a.point && b.before == b.point {
                    PathCmd::Line(b.point)
                } else {
                    PathCmd::Cubic(a.after, b.before, b.point)
                }
            };
            for pair in sub.anchors.windows(2) {
                out.push(segment(&pair[0], &pair[1]));
            }
            if sub.closed {
                if let Some(last) = sub.anchors.last() {
                    out.push(segment(last, first));
                }
                out.push(PathCmd::Close);
            }
        }
        out
    }
}
