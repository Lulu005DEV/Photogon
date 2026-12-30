//! Settings of the shape tools and of the Pen's modes.

use photogon_core::Rgba8;
use photogon_core::doc::{Arrowheads, CombineOp, LineCap, LineJoin, StrokeAlign, StrokeStyle};
use photogon_core::fill::Fill;
use serde::{Deserialize, Serialize};

/// What drawing makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawMode {
    /// A shape layer.
    #[default]
    Shape,
    /// An outline in the Paths panel.
    Path,
    /// Pixels on the active layer.
    Pixels,
}

impl DrawMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Shape => "Shape",
            Self::Path => "Path",
            Self::Pixels => "Pixels",
        }
    }
}

/// How a drag sets the size of a new shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sizing {
    #[default]
    Free,
    /// Width and height alike.
    Square,
    Fixed,
    Proportional,
}

impl Sizing {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Free, "Unconstrained"),
        (Self::Square, "Square"),
        (Self::Fixed, "Fixed Size"),
        (Self::Proportional, "Proportional"),
    ];
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ShapeOptions {
    pub mode: DrawMode,
    /// What the Pen tools make; they have no Pixels mode.
    pub pen_mode: DrawMode,
    /// Corner radius of rectangles, triangles and polygons.
    pub radius: f32,
    pub sides: u32,
    /// The inner radius of a star as a share of the outer one; 1 is a plain
    /// polygon.
    pub star_ratio: f32,
    pub star_smooth: bool,
    pub arrows: Arrowheads,
    /// Name of the custom shape in the library.
    pub custom: String,
    pub fill: bool,
    /// A gradient or pattern used instead of the foreground colour.
    pub paint: Option<Fill>,
    pub stroke: bool,
    pub stroke_color: Rgba8,
    pub stroke_paint: Option<Fill>,
    pub stroke_width: f32,
    pub cap: LineCap,
    pub join: LineJoin,
    pub align: StrokeAlign,
    pub dash: [f32; 2],
    /// `None` makes a new layer; otherwise the shape joins the active one.
    pub combine: Option<CombineOp>,
    /// How a new part of a path meets the parts before it.
    pub path_op: CombineOp,
    /// New shapes sit on whole pixels.
    pub align_edges: bool,
    pub sizing: Sizing,
    pub fixed: [f32; 2],
    pub ratio: [f32; 2],
    pub from_center: bool,
    /// Pixels mode.
    pub opacity: f32,
    pub blend: photogon_core::blend::BlendMode,
    pub anti_alias: bool,
    /// The Pen shows the next segment before the click.
    pub rubber_band: bool,
    /// The Pen adds a point on a segment and removes one it clicks.
    pub auto_add_delete: bool,
}

impl Default for ShapeOptions {
    fn default() -> Self {
        Self {
            mode: DrawMode::Shape,
            pen_mode: DrawMode::Path,
            radius: 0.0,
            sides: 5,
            star_ratio: 1.0,
            star_smooth: false,
            arrows: Arrowheads::default(),
            custom: "Heart".into(),
            fill: true,
            paint: None,
            stroke: false,
            stroke_color: [0, 0, 0, 255],
            stroke_paint: None,
            stroke_width: 4.0,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
            align: StrokeAlign::Inside,
            dash: [0.0; 2],
            combine: None,
            path_op: CombineOp::Add,
            align_edges: true,
            sizing: Sizing::Free,
            fixed: [200.0, 200.0],
            ratio: [1.0, 1.0],
            from_center: false,
            opacity: 1.0,
            blend: photogon_core::blend::BlendMode::Normal,
            anti_alias: true,
            rubber_band: false,
            auto_add_delete: true,
        }
    }
}

impl ShapeOptions {
    /// The stroke as set up now, whether or not it is switched on.
    pub fn stroke_style(&self, color: Rgba8) -> StrokeStyle {
        StrokeStyle {
            color,
            width: self.stroke_width,
            cap: self.cap,
            join: self.join,
            align: self.align,
            dash: self.dash,
        }
    }
}
