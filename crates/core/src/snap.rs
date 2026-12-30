//! Snapping: pulling a position onto the nearest guide, grid line, layer
//! edge, slice edge or border of the picture when it is within a few pixels.

use serde::{Deserialize, Serialize};

use crate::doc::{Document, LayerId, Orientation};
use crate::geom::IRect;

mod smart;

pub use smart::{Align, AlignLine, smart_align};

/// What a position was pulled onto. Earlier kinds win a tie.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Guide,
    Layer,
    Slice,
    Bounds,
    Grid,
}

/// Which things snapping looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SnapTo {
    pub guides: bool,
    pub grid: bool,
    pub layers: bool,
    pub slices: bool,
    pub bounds: bool,
}

impl Default for SnapTo {
    fn default() -> Self {
        Self {
            guides: true,
            grid: true,
            layers: true,
            slices: true,
            bounds: true,
        }
    }
}

/// Grid lines every `spacing / subdivisions` pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grid {
    pub spacing: f32,
    pub subdivisions: u32,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            spacing: 64.0,
            subdivisions: 4,
        }
    }
}

impl Grid {
    /// The distance between neighbouring lines (never below one pixel).
    pub fn step(&self) -> f32 {
        (self.spacing / self.subdivisions.max(1) as f32).max(1.0)
    }
}

/// A line found by snapping: its position and what it belongs to.
pub type Hit = (f32, Kind);

/// Where a point landed, and which line caught each coordinate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapped {
    pub x: f32,
    pub y: f32,
    pub on_x: Option<Hit>,
    pub on_y: Option<Hit>,
}

/// A move that lines something up, with the line it lined up on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shift {
    pub by: f32,
    pub line: Hit,
}

/// Every line a position may snap to, gathered once and reused.
#[derive(Clone, Debug, Default)]
pub struct Targets {
    xs: Vec<Hit>,
    ys: Vec<Hit>,
    grid: Option<f32>,
}

fn nearest(list: &[Hit], grid: Option<f32>, v: f32, within: f32) -> Option<Hit> {
    let mut best: Option<(f32, Hit)> = None;
    let mut offer = |gap: f32, hit: Hit| {
        if gap <= within && best.is_none_or(|(g, h)| (gap, hit.1) < (g, h.1)) {
            best = Some((gap, hit));
        }
    };
    list.iter().for_each(|&hit| offer((hit.0 - v).abs(), hit));
    if let Some(step) = grid {
        let line = (v / step).round() * step;
        offer((line - v).abs(), (line, Kind::Grid));
    }
    best.map(|(_, hit)| hit)
}

impl Targets {
    /// The lines of `doc` that `to` asks for. Layers in `skip` (the ones being
    /// moved) are left out.
    pub fn gather(doc: &Document, to: SnapTo, grid: Grid, skip: &[LayerId]) -> Self {
        let mut t = Self::default();
        if to.guides {
            for g in &doc.extras.marks.guides {
                match g.orientation {
                    Orientation::Vertical => t.xs.push((g.at, Kind::Guide)),
                    Orientation::Horizontal => t.ys.push((g.at, Kind::Guide)),
                }
            }
        }
        if to.grid {
            t.grid = Some(grid.step());
        }
        if to.bounds {
            let c = doc.canvas();
            t.xs.extend([(0.0, Kind::Bounds), (c.w as f32, Kind::Bounds)]);
            t.ys.extend([(0.0, Kind::Bounds), (c.h as f32, Kind::Bounds)]);
        }
        if to.slices {
            for r in doc.extras.marks.slices.iter().map(|s| s.rect) {
                t.xs.extend([(r.x as f32, Kind::Slice), (r.right() as f32, Kind::Slice)]);
                t.ys.extend([(r.y as f32, Kind::Slice), (r.bottom() as f32, Kind::Slice)]);
            }
        }
        if to.layers {
            for r in layer_rects(doc, skip) {
                t.xs.extend([(r.x as f32, Kind::Layer), (r.right() as f32, Kind::Layer)]);
                t.ys.extend([(r.y as f32, Kind::Layer), (r.bottom() as f32, Kind::Layer)]);
            }
        }
        t
    }

    pub fn is_empty(&self) -> bool {
        self.xs.is_empty() && self.ys.is_empty() && self.grid.is_none()
    }

    pub fn snap_x(&self, x: f32, within: f32) -> Option<Hit> {
        nearest(&self.xs, self.grid, x, within)
    }

    pub fn snap_y(&self, y: f32, within: f32) -> Option<Hit> {
        nearest(&self.ys, self.grid, y, within)
    }

    pub fn point(&self, (x, y): (f32, f32), within: f32) -> Snapped {
        let (on_x, on_y) = (self.snap_x(x, within), self.snap_y(y, within));
        Snapped {
            x: on_x.map_or(x, |h| h.0),
            y: on_y.map_or(y, |h| h.0),
            on_x,
            on_y,
        }
    }

    /// How far a span from `lo` to `hi` must move for its start, middle or end
    /// to land on a line; `None` when none is close enough. `across` picks x.
    pub fn span(&self, across: bool, lo: f32, hi: f32, within: f32) -> Option<Shift> {
        [lo, (lo + hi) / 2.0, hi]
            .into_iter()
            .filter_map(|v| {
                let line = if across {
                    self.snap_x(v, within)?
                } else {
                    self.snap_y(v, within)?
                };
                Some(Shift {
                    by: line.0 - v,
                    line,
                })
            })
            .min_by(|a, b| a.by.abs().total_cmp(&b.by.abs()))
    }
}

/// The bounds of every visible layer with pixels, except those in `skip`.
pub fn layer_rects(doc: &Document, skip: &[LayerId]) -> Vec<IRect> {
    doc.layers()
        .filter(|l| l.props.visible && !l.is_group() && !skip.contains(&l.id))
        .map(|l| doc.content_bounds(l.id))
        .filter(|r| !r.is_empty())
        .take(400)
        .collect()
}
