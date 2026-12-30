//! What a shape layer is made of: an outline, a fill and a stroke. The
//! layer's pixels are a rendering of this.

use serde::{Deserialize, Serialize};

use super::spec::{IDENTITY, Matrix};
use crate::color::Rgba8;
use crate::fill::Fill;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PathCmd {
    Move([f32; 2]),
    Line([f32; 2]),
    Cubic([f32; 2], [f32; 2], [f32; 2]),
    Close,
}

/// How the parts of a combined shape meet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombineOp {
    /// Everything either part covers.
    #[default]
    Add,
    /// What the earlier parts cover, less this part.
    Subtract,
    /// Only where both overlap.
    Intersect,
    /// Where exactly one covers, so overlaps become holes.
    Exclude,
}

/// Arrowheads on a line, sized by its weight.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Arrowheads {
    pub start: bool,
    pub end: bool,
    /// 5.0 is five times the weight of the line.
    pub width: f32,
    pub length: f32,
    /// How far the back of the head is drawn in (or out), -0.5 to 0.5.
    pub concavity: f32,
}

impl Default for Arrowheads {
    fn default() -> Self {
        Self {
            start: false,
            end: false,
            width: 5.0,
            length: 10.0,
            concavity: 0.0,
        }
    }
}

/// One outline of a combined shape, placed by its own matrix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShapePart {
    pub op: CombineOp,
    pub kind: ShapeKind,
    pub width: f32,
    pub height: f32,
    pub transform: Matrix,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ShapeKind {
    /// One radius for every corner.
    Rectangle {
        radius: f32,
    },
    Ellipse,
    /// From (0, 0) to (width, height).
    Line,
    /// The same with arrowheads.
    Arrow {
        heads: Arrowheads,
    },
    Polygon {
        sides: u32,
        #[serde(default)]
        radius: f32,
    },
    Path {
        commands: Vec<PathCmd>,
        /// Where parts overlap is a hole, whichever way they run. Without it
        /// only parts that run the other way cut holes, as letters need.
        #[serde(default)]
        holes: bool,
    },
    /// Radii for the top left, top right, bottom right and bottom left.
    RoundedRect {
        radii: [f32; 4],
    },
    /// Apex at the top middle, with rounded corners if `radius` is above 0.
    Triangle {
        radius: f32,
    },
    /// `ratio` is the inner radius as a share of the outer one. `radius`
    /// rounds the points; `smooth` rounds the indents too.
    Star {
        points: u32,
        ratio: f32,
        radius: f32,
        smooth: bool,
    },
    /// An outline drawn in a 1 x 1 box and stretched to width x height.
    Custom {
        commands: Vec<PathCmd>,
    },
    /// Parts joined one after another, each by its own operation.
    Combined {
        parts: Vec<ShapePart>,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineCap {
    Butt,
    /// What 0.1.0 always drew.
    #[default]
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineJoin {
    Miter,
    /// What 0.1.0 always drew.
    #[default]
    Round,
    Bevel,
}

/// Which side of the outline a stroke sits on. Open lines are always centred.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrokeAlign {
    #[default]
    Centre,
    Inside,
    Outside,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrokeStyle {
    pub color: Rgba8,
    pub width: f32,
    #[serde(default)]
    pub cap: LineCap,
    #[serde(default)]
    pub join: LineJoin,
    #[serde(default)]
    pub align: StrokeAlign,
    /// Dash and gap lengths in stroke widths; 0 for a solid line.
    #[serde(default)]
    pub dash: [f32; 2],
}

impl StrokeStyle {
    /// A plain solid stroke.
    pub fn solid(color: Rgba8, width: f32) -> Self {
        Self {
            color,
            width,
            cap: LineCap::Round,
            join: LineJoin::Round,
            align: StrokeAlign::Centre,
            dash: [0.0; 2],
        }
    }

    pub fn is_dashed(&self) -> bool {
        // A dash of no length is a dot, given round or square ends.
        self.dash[1] > 0.0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShapeSpec {
    pub kind: ShapeKind,
    pub width: f32,
    pub height: f32,
    /// The fill colour; `None` for no fill.
    pub fill: Option<Rgba8>,
    pub stroke: Option<StrokeStyle>,
    pub transform: Matrix,
    /// A gradient or pattern used instead of the fill colour. It only shows
    /// while `fill` is set.
    #[serde(default)]
    pub paint: Option<Fill>,
    /// A gradient or pattern in place of the stroke's colour.
    #[serde(default)]
    pub stroke_paint: Option<Fill>,
}

impl Default for ShapeSpec {
    fn default() -> Self {
        Self {
            kind: ShapeKind::Rectangle { radius: 0.0 },
            width: 0.0,
            height: 0.0,
            fill: None,
            stroke: None,
            transform: IDENTITY,
            paint: None,
            stroke_paint: None,
        }
    }
}

impl ShapeSpec {
    /// A line, which is only its stroke and has no inside.
    pub fn is_line(&self) -> bool {
        matches!(self.kind, ShapeKind::Line | ShapeKind::Arrow { .. })
    }
}
