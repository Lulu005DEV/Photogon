//! Where a tab or a group dropped with the mouse ends up, and where to draw
//! the blue line that says so.

use egui::{Pos2, Rect, pos2};

use super::layout::{PanelId, Side, Spot};
use super::layout_ops::{Dragged, Target};

/// How near the side of the picture area or of a column a drop has to be to
/// make a new column there, in points.
pub const EDGE: f32 = 30.0;
const COLUMN_EDGE: f32 = 10.0;

/// One group as it was drawn.
#[derive(Clone, Debug)]
pub struct Strip {
    pub spot: Spot,
    /// The row of tabs, or the stack of icons.
    pub bar: Rect,
    pub tabs: Vec<(PanelId, Rect)>,
    pub whole: Rect,
    /// Tabs run downwards (an icon column).
    pub icons: bool,
}

/// What was on screen when the panel was let go.
#[derive(Clone, Debug)]
pub struct Geometry {
    pub strips: Vec<Strip>,
    pub columns: Vec<(Side, usize, Rect)>,
    pub canvas: Rect,
    /// The document tabs, by their ids.
    pub tabs: Vec<(u64, Rect)>,
}

impl Default for Geometry {
    fn default() -> Self {
        Self {
            strips: Vec::new(),
            columns: Vec::new(),
            canvas: Rect::NOTHING,
            tabs: Vec::new(),
        }
    }
}

impl Strip {
    /// The tab a drop here goes in front of.
    fn tab_at(&self, at: Pos2) -> usize {
        let before = |r: &Rect| {
            if self.icons {
                r.center().y < at.y
            } else {
                r.center().x < at.x
            }
        };
        self.tabs.iter().filter(|(_, r)| before(r)).count()
    }
}

impl Geometry {
    pub fn clear(&mut self) {
        self.strips.clear();
        self.columns.clear();
        self.tabs.clear();
    }

    /// The groups of one column, top to bottom.
    fn stack(&self, side: Side, column: usize) -> Vec<Rect> {
        let mine = |s: &&Strip| matches!(s.spot, Spot::Dock { side: a, column: b, .. } if (a, b) == (side, column));
        self.strips.iter().filter(mine).map(|s| s.whole).collect()
    }

    fn count(&self, side: Side) -> usize {
        self.columns.iter().filter(|c| c.0 == side).count()
    }
}

pub fn target(geo: &Geometry, what: Dragged, at: Pos2) -> Target {
    let mine =
        |s: &Strip| matches!(what, Dragged::Group(id) if s.tabs.iter().any(|(t, _)| *t == id));
    // Floating groups were drawn last and lie on top.
    for s in geo.strips.iter().rev().filter(|s| !mine(s)) {
        if s.bar.contains(at) {
            return Target::Join {
                spot: s.spot,
                tab: s.tab_at(at),
            };
        }
        if matches!(s.spot, Spot::Float(_)) && s.whole.contains(at) {
            return float(at);
        }
    }
    if let Some(&(side, column, rect)) = geo.columns.iter().find(|c| c.2.contains(at)) {
        // Column 0 is the one at the window's edge.
        let (low, high) = match side {
            Side::Left => (column, column + 1),
            Side::Right => (column + 1, column),
        };
        if at.x < rect.left() + COLUMN_EDGE {
            return Target::Column { side, column: low };
        }
        if at.x > rect.right() - COLUMN_EDGE {
            return Target::Column { side, column: high };
        }
        let above = |r: &&Rect| r.center().y < at.y;
        let group = geo.stack(side, column).iter().filter(above).count();
        return Target::Between {
            side,
            column,
            group,
        };
    }
    if geo.canvas.contains(at) {
        for (side, near) in [
            (Side::Left, at.x < geo.canvas.left() + EDGE),
            (Side::Right, at.x > geo.canvas.right() - EDGE),
        ] {
            if near {
                let column = geo.count(side);
                return Target::Column { side, column };
            }
        }
    }
    float(at)
}

/// The window's corner is a little up and left of the pointer, so that the
/// pointer is still on the tab.
fn float(at: Pos2) -> Target {
    Target::Float([(at.x - 24.0).max(0.0), (at.y - 12.0).max(0.0)])
}

/// What to draw for a drop: a blue line, and the group it would join.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mark {
    pub line: Option<[Pos2; 2]>,
    pub around: Option<Rect>,
}

pub fn mark(geo: &Geometry, target: Target) -> Mark {
    match target {
        Target::Float(_) => Mark::default(),
        Target::Join { spot, tab } => {
            let Some(s) = geo.strips.iter().find(|s| s.spot == spot) else {
                return Mark::default();
            };
            let edge = |r: Rect, end: bool| match (s.icons, end) {
                (true, false) => [r.left_top(), r.right_top()],
                (true, true) => [r.left_bottom(), r.right_bottom()],
                (false, false) => [r.left_top(), r.left_bottom()],
                (false, true) => [r.right_top(), r.right_bottom()],
            };
            let line = match s.tabs.get(tab) {
                Some((_, r)) => Some(edge(*r, false)),
                None => s.tabs.last().map(|(_, r)| edge(*r, true)),
            };
            Mark {
                line,
                around: Some(s.bar),
            }
        }
        Target::Between {
            side,
            column,
            group,
        } => {
            let stack = geo.stack(side, column);
            let y = match stack.get(group) {
                Some(r) => r.top(),
                None => stack.last().map_or(0.0, |r| r.bottom()),
            };
            let rect = geo.columns.iter().find(|c| (c.0, c.1) == (side, column));
            Mark {
                line: rect.map(|c| [pos2(c.2.left(), y), pos2(c.2.right(), y)]),
                around: None,
            }
        }
        Target::Column { side, column } => {
            let edge = |i: usize, outer: bool| {
                let c = geo.columns.iter().find(|c| (c.0, c.1) == (side, i))?;
                Some(match (side, outer) {
                    (Side::Left, true) | (Side::Right, false) => c.2.left(),
                    _ => c.2.right(),
                })
            };
            let inner = column.checked_sub(1).and_then(|i| edge(i, false));
            let x = inner.or(edge(column, true)).unwrap_or(match side {
                Side::Left => geo.canvas.left(),
                Side::Right => geo.canvas.right(),
            });
            let (top, bottom) = geo
                .columns
                .first()
                .map_or((geo.canvas.top(), geo.canvas.bottom()), |c| {
                    (c.2.top(), c.2.bottom())
                });
            Mark {
                line: Some([pos2(x, top), pos2(x, bottom)]),
                around: None,
            }
        }
    }
}
