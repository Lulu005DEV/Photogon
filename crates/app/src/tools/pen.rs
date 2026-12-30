//! What the Pen tools keep between clicks, and removing points. The Pen
//! itself is in `pen_draw`.

use photogon_core::doc::{Anchor, PenPath, Point, SubPath};
use photogon_core::{Document, LayerId};

use super::path_place::Place;
use crate::app::PhotogonApp;
use crate::session::Tab;

/// Screen distance within which a click grabs a point.
pub(super) const REACH: f32 = 8.0;

/// An anchor, as (subpath, index).
pub type Spot = (usize, usize);

/// Tools that draw or edit the current path.
pub fn uses_paths(tool: super::Tool) -> bool {
    use super::Tool as T;
    matches!(
        tool,
        T::Pen
            | T::FreeformPen
            | T::CurvaturePen
            | T::AddAnchor
            | T::DeleteAnchor
            | T::ConvertPoint
            | T::PathSelect
            | T::DirectSelect
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Drag {
    /// Pulling handles out of a point that was just placed.
    New(Spot),
    Anchor(Spot),
    /// The same, and the point goes if the pointer never moved.
    Doomed(Spot),
    Handle(Spot, bool),
}

#[derive(Default)]
pub struct PenState {
    /// Which of the document's paths is being edited.
    pub path: usize,
    /// New clicks extend the last subpath.
    pub drawing: bool,
    pub selected: Option<Spot>,
    pub(super) drag: Option<Drag>,
    /// The shape layer whose outline was put aside for another path.
    pub off_shape: Option<LayerId>,
    /// No path is chosen: the next one drawn is a new Work Path.
    pub unchosen: bool,
    /// The open picture whose path was drawn or picked in it. That path is
    /// seen with every tool.
    pub shown_in: Option<u64>,
    /// What Path Selection and Direct Selection have picked.
    pub pick: super::path_pick::PickState,
    /// The freehand stroke being drawn, in document pixels.
    pub trace: Vec<Point>,
    /// Points the Curvature Pen keeps flowing into a smooth curve.
    pub flowing: Vec<Spot>,
    /// The point being moved by Curvature Pen or Add Anchor Point.
    pub moving: Option<Spot>,
}

impl PenState {
    /// Ends the open subpath; the next click starts another.
    pub fn finish(&mut self) {
        self.drawing = false;
        self.selected = None;
        self.pick.clear();
    }

    pub fn release(&mut self) {
        self.drag = None;
        self.trace.clear();
        self.flowing.clear();
        self.moving = None;
        self.finish();
    }

    /// The path picked in the Paths panel.
    pub fn saved<'a>(&self, tab: &'a Tab) -> Option<&'a PenPath> {
        let last = tab.doc.paths.len().checked_sub(1)?;
        tab.doc.paths.get(self.path.min(last))
    }
}

pub(super) fn anchor(path: &mut PenPath, spot: Spot) -> Option<&mut Anchor> {
    path.subpaths.get_mut(spot.0)?.anchors.get_mut(spot.1)
}

/// Takes a point out of a path, and its subpath with the last one.
pub(super) fn drop_anchor(path: &mut PenPath, (s, i): Spot) {
    let Some(sub) = path.subpaths.get_mut(s).filter(|sub| i < sub.anchors.len()) else {
        return;
    };
    sub.anchors.remove(i);
    if sub.anchors.is_empty() {
        path.subpaths.remove(s);
    }
}

/// A shape layer with nothing left of its outline goes.
pub(super) fn tidy(doc: &mut Document, place: Place) {
    if let Place::Shape(id) = place
        && place.read(doc).is_some_and(|p| p.subpaths.is_empty())
    {
        doc.remove(id);
    }
}

/// Backspace removes the selected point.
pub fn remove_anchor(app: &mut PhotogonApp) {
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let Some((s, i)) = pen.selected else {
        return;
    };
    let place = pen.place(tab);
    tab.edit("Delete Anchor Point", |doc| {
        let Some(mut path) = place.open(doc) else {
            return;
        };
        drop_anchor(&mut path, (s, i));
        drop(path);
        tidy(doc, place);
    });
    // Keep deleting backwards along the open subpath.
    let left = pen.current(tab);
    let left = left.as_ref().and_then(|p| p.subpaths.get(s));
    let last = |sub: &SubPath| sub.anchors.len().checked_sub(1);
    pen.selected = left
        .and_then(last)
        .map(|last| (s, i.saturating_sub(1).min(last)));
    pen.drawing &= pen.selected.is_some();
}
