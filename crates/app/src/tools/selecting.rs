//! Rectangle and ellipse marquees, and what all selection tools share.

use egui::Context;
use photogon_core::select::{self, Coverage, SelectOp};
use photogon_core::transform::shift_plane;
use photogon_core::{Document, IRect, Plane};

use super::marquee_style::styled;
use super::{Phase, Pointer, Tool};
use crate::app::PhotogonApp;

pub struct SelectDrag {
    pub op: SelectOp,
    /// Shift and Alt shape the marquee unless they chose the operation.
    keys_free: bool,
    /// The selection as it was, while it is being dragged around.
    moving: Option<Plane<u8>>,
    pub rect: IRect,
}

impl SelectDrag {
    /// Draws a new marquee, rather than moving the selection's outline.
    pub fn is_new(&self) -> bool {
        self.moving.is_none()
    }

    /// A plain rectangle drag that does not move an existing selection.
    pub(super) fn plain(op: SelectOp) -> Self {
        Self {
            op,
            keys_free: false,
            moving: None,
            rect: IRect::EMPTY,
        }
    }
}

/// The operation for a new shape, and whether modifier keys remain free.
pub(super) fn operation(app: &PhotogonApp, p: Pointer) -> (SelectOp, bool) {
    let selected = app.tab().is_some_and(|t| t.doc.selection.is_some());
    match (p.shift, p.alt) {
        (true, true) if selected => (SelectOp::Intersect, false),
        (true, false) if selected => (SelectOp::Add, false),
        (false, true) if selected => (SelectOp::Subtract, false),
        _ => (app.tools.options.select_op, true),
    }
}

/// Combines a shape with the selection, off the UI thread if it must blur.
pub fn commit(
    app: &mut PhotogonApp,
    ctx: &Context,
    op: SelectOp,
    shape: impl FnOnce(&Document) -> Coverage + Send + 'static,
) {
    let feather = app.tools.options.feather;
    let step = app.tools.current.step();
    let run = move |doc: &mut Document| {
        let coverage = shape(doc);
        select::apply(doc, coverage, op, feather);
        true
    };
    if feather > 0.0 {
        app.edit_job(ctx, step, run);
    } else if let Some(tab) = app.tab_mut() {
        tab.edit(step, run);
    }
}

/// Like `commit`, for slow shapes: they are always worked out off the UI
/// thread, and an empty shape changes nothing.
pub fn commit_coverage(
    app: &mut PhotogonApp,
    ctx: &Context,
    label: &'static str,
    op: SelectOp,
    shape: impl FnOnce(&Document) -> Coverage + Send + 'static,
) {
    commit_coverage_notes(app, ctx, label, op, |doc| (shape(doc), Vec::new()));
}

/// The same for a shape that comes with something to tell.
pub fn commit_coverage_notes(
    app: &mut PhotogonApp,
    ctx: &Context,
    label: &'static str,
    op: SelectOp,
    shape: impl FnOnce(&Document) -> (Coverage, Vec<String>) + Send + 'static,
) {
    let feather = app.tools.options.feather;
    app.edit_job_missing(ctx, label, "nothing was found there.", move |doc| {
        let (coverage, notes) = shape(doc);
        if coverage.data.iter().all(|&v| v == 0) {
            return None;
        }
        select::apply(doc, coverage, op, feather);
        Some(notes)
    });
}

pub(super) fn deselect(app: &mut PhotogonApp) {
    if let Some(tab) = app.tab_mut() {
        tab.edit("Deselect", select::deselect);
    }
}

pub fn drag(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    match p.phase {
        Phase::Press => {
            let (op, keys_free) = operation(app, p);
            let Some(tab) = app.tabs.get_mut(app.current) else {
                return;
            };
            let inside = tab
                .doc
                .selection
                .as_ref()
                .is_some_and(|s| s.get(p.x.floor() as i32, p.y.floor() as i32) >= 128);
            // Dragging inside the selection moves its outline.
            let moving = (inside && keys_free && op == SelectOp::Replace)
                .then(|| tab.doc.selection.clone())
                .flatten();
            if moving.is_some() {
                tab.finish_gesture();
                tab.begin_gesture("Move Selection");
            }
            app.tools.select = Some(SelectDrag {
                op,
                keys_free,
                moving,
                rect: IRect::EMPTY,
            });
        }
        Phase::Drag | Phase::Release => update(app, ctx, p),
    }
}

fn update(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    let anchor = app.tools.anchor;
    let anti_alias = app.tools.options.anti_alias;
    let ellipse = app.tools.current == Tool::EllipseSelect;
    let style = app.tools.options.pick;
    let Some(state) = &mut app.tools.select else {
        return;
    };
    let done = p.phase == Phase::Release;
    let still = (p.x - anchor.0).abs() < 0.5 && (p.y - anchor.1).abs() < 0.5;
    if let Some(original) = &state.moving {
        let (dx, dy) = ((p.x - anchor.0).round(), (p.y - anchor.1).round());
        let moved = shift_plane(original, dx as i32, dy as i32);
        if done {
            app.tools.select = None;
        }
        let Some(tab) = app.tabs.get_mut(app.current) else {
            return;
        };
        tab.doc.selection = Some(moved);
        if done {
            if still {
                // A plain click inside the selection removes it.
                tab.doc.selection = None;
            } else {
                clip_to_canvas(&mut tab.doc);
            }
            tab.finish_gesture();
        }
        return;
    }
    let free = state.keys_free;
    state.rect = styled(anchor, (p.x, p.y), free && p.shift, free && p.alt, &style);
    if !done {
        return;
    }
    let (rect, op) = (state.rect, state.op);
    app.tools.select = None;
    if !rect.is_empty() {
        commit(app, ctx, op, move |doc| {
            if ellipse {
                select::ellipse(rect, doc.canvas(), anti_alias)
            } else {
                select::rectangle(rect, doc.canvas())
            }
        });
    } else if op == SelectOp::Replace {
        deselect(app);
    }
}

pub(super) fn clip_to_canvas(doc: &mut Document) {
    let rect = doc.canvas();
    if let Some(plane) = &doc.selection {
        let data = plane.read_rect(rect);
        select::apply(doc, Coverage { rect, data }, SelectOp::Replace, 0.0);
    }
}
