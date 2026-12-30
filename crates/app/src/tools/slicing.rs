//! Slice and Slice Select: rectangles of the picture that are exported as
//! files of their own. Slices live in the project, never in the pixels.

use photogon_core::IRect;
use photogon_core::doc::SliceFormat;
use serde::{Deserialize, Serialize};

use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// The format new slices are given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SliceOptions {
    pub format: SliceFormat,
}

/// The edges a drag takes hold of: -1 for left or top, 1 for right or
/// bottom, 0 for neither. `Grip(0, 0)` holds the whole slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip(pub i32, pub i32);

/// What the two tools are doing, and the slice they have selected.
#[derive(Debug, Default)]
pub struct Slicing {
    pub selected: Option<u32>,
    /// The slice as it was when the drag began, and what is held.
    drag: Option<(IRect, Grip)>,
    /// The rectangle being drawn, in document pixels.
    pub rubber: Option<IRect>,
    /// A name being typed and the slice it is for.
    pub draft: Option<(u32, String)>,
}

fn edge(p: f32) -> i32 {
    p.round() as i32
}

fn bounds(app: &PhotogonApp) -> IRect {
    let (w, h) = app.tab().map_or((0, 0), |t| (t.doc.width, t.doc.height));
    IRect::new(0, 0, w as i32, h as i32)
}

/// The slice at the pointer, if it is selected and the pointer is on it or
/// close to one of its edges.
fn grip(rect: IRect, at: (f32, f32), reach: f32) -> Option<Grip> {
    let near = |a: f32, lo: i32, hi: i32| {
        if (a - lo as f32).abs() <= reach && a <= hi as f32 + reach {
            -1
        } else if (a - hi as f32).abs() <= reach && a >= lo as f32 - reach {
            1
        } else {
            0
        }
    };
    let inside = at.0 >= rect.x as f32 - reach
        && at.0 <= rect.right() as f32 + reach
        && at.1 >= rect.y as f32 - reach
        && at.1 <= rect.bottom() as f32 + reach;
    let grip = Grip(
        near(at.0, rect.x, rect.right()),
        near(at.1, rect.y, rect.bottom()),
    );
    inside.then_some(grip)
}

/// `rect` with the held edges moved by `by`, or the whole of it moved.
fn dragged(rect: IRect, grip: Grip, by: (i32, i32), canvas: IRect) -> IRect {
    if grip == Grip(0, 0) {
        let x = (rect.x + by.0).clamp(0, (canvas.w - rect.w).max(0));
        let y = (rect.y + by.1).clamp(0, (canvas.h - rect.h).max(0));
        return IRect::new(x, y, rect.w, rect.h);
    }
    let (mut x0, mut y0, mut x1, mut y1) = (rect.x, rect.y, rect.right(), rect.bottom());
    match grip.0 {
        -1 => x0 = (x0 + by.0).clamp(0, x1 - 1),
        1 => x1 = (x1 + by.0).clamp(x0 + 1, canvas.w),
        _ => {}
    }
    match grip.1 {
        -1 => y0 = (y0 + by.1).clamp(0, y1 - 1),
        1 => y1 = (y1 + by.1).clamp(y0 + 1, canvas.h),
        _ => {}
    }
    IRect::new(x0, y0, x1 - x0, y1 - y0)
}

impl Slicing {
    /// Forgets a drag in progress, as when another tool is chosen.
    pub fn cancel(&mut self) {
        self.drag = None;
        self.rubber = None;
    }
}

/// Slice: drag a rectangle to make a slice.
pub fn draw_pointer(app: &mut PhotogonApp, p: Pointer) {
    let from = (edge(app.tools.anchor.0), edge(app.tools.anchor.1));
    let rect = IRect::from_corners(from.0, from.1, edge(p.x), edge(p.y));
    match p.phase {
        Phase::Press => app.tools.slicing.rubber = None,
        Phase::Drag => app.tools.slicing.rubber = Some(rect),
        Phase::Release => {
            app.tools.slicing.rubber = None;
            let (canvas, format) = (bounds(app), app.tools.options.slices.format);
            let Some(tab) = app.tab_mut() else {
                return;
            };
            let added = tab.edit("Slice", |doc| {
                doc.extras.marks.add_slice(rect, canvas, format)
            });
            if let Some(id) = added {
                app.tools.slicing.selected = Some(id);
                app.status = format!("Slice {id}: {} \u{d7} {} px", rect.w, rect.h);
            }
        }
    }
}

/// Slice Select: click selects, drag moves, dragging an edge resizes.
pub fn select_pointer(app: &mut PhotogonApp, view: View, p: Pointer) {
    let canvas = bounds(app);
    let reach = (6.0 / view.scale()).max(1.0);
    let selected = app.tools.slicing.selected;
    match p.phase {
        Phase::Press => {
            let Some(tab) = app.tab() else {
                return;
            };
            let marks = &tab.doc.extras.marks;
            let find = |id: u32| marks.slices.iter().find(|s| s.id == id);
            let on_selected = selected
                .and_then(find)
                .and_then(|s| grip(s.rect, (p.x, p.y), reach).map(|g| (s.id, s.rect, g)));
            let pick = on_selected.or_else(|| {
                let s = find(marks.slice_at(p.x.floor() as i32, p.y.floor() as i32)?)?;
                Some((s.id, s.rect, Grip(0, 0)))
            });
            app.tools.slicing.selected = pick.map(|(id, _, _)| id);
            app.tools.slicing.drag = pick.map(|(_, rect, g)| (rect, g));
        }
        Phase::Drag | Phase::Release => {
            let (Some((start, grip)), Some(id)) = (app.tools.slicing.drag, selected) else {
                return;
            };
            let by = (
                edge(p.x) - edge(app.tools.anchor.0),
                edge(p.y) - edge(app.tools.anchor.1),
            );
            let now = dragged(start, grip, by, canvas);
            if let Some(tab) = app.tab_mut() {
                if now != start {
                    let label = if grip == Grip(0, 0) {
                        "Move slice"
                    } else {
                        "Resize slice"
                    };
                    tab.begin_gesture(label);
                }
                let started = tab.gesture_start().is_some();
                if let Some(slice) = tab.doc.extras.marks.slice_mut(id)
                    && started
                {
                    slice.rect = now;
                }
                if p.phase == Phase::Release {
                    tab.finish_gesture();
                }
            }
            if p.phase == Phase::Release {
                app.tools.slicing.drag = None;
            }
        }
    }
}

/// Slice Select with a slice chosen takes the Delete key for itself.
pub fn owns_delete(app: &PhotogonApp) -> bool {
    let chosen = app.tools.slicing.selected;
    app.tools.current == super::Tool::SliceSelect
        && app.tab().is_some_and(|t| {
            t.doc
                .extras
                .marks
                .slices
                .iter()
                .any(|s| Some(s.id) == chosen)
        })
}

/// Delete removes the selected slice.
pub fn delete(app: &mut PhotogonApp) {
    let Some(id) = app.tools.slicing.selected.take() else {
        return;
    };
    if let Some(tab) = app.tab_mut() {
        tab.edit("Delete Slice", |doc| {
            doc.extras.marks.slices.retain(|s| s.id != id);
        });
    }
}
