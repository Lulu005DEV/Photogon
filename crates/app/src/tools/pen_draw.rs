//! The Pen tool. Click for corners, drag for curves, click the first point to
//! close. Alt-click a point to make it a corner. With Auto Add/Delete a click
//! on the outline adds a point and a click on a point removes it.

use egui::pos2;
use photogon_core::doc::{Anchor, PenPath, Point};

use super::pen::{Drag, REACH, Spot, anchor};
use super::pen_start::{new_line, resume};
use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::icons::Icon;

/// How close to the outline a click adds a point, in screen points.
const ON_LINE: f32 = 5.0;

/// The handle or anchor under a document position, handles of the selected
/// point first.
pub(super) fn hit(path: &PenPath, selected: Option<Spot>, at: Point, view: View) -> Option<Drag> {
    let screen = |p: Point| view.to_screen(pos2(p[0], p[1]));
    let near = |p: Point| screen(p).distance(screen(at)) <= REACH;
    if let Some(spot) = selected
        && let Some(a) = path
            .subpaths
            .get(spot.0)
            .and_then(|s| s.anchors.get(spot.1))
    {
        for (handle, after) in [(a.after, true), (a.before, false)] {
            if handle != a.point && near(handle) {
                return Some(Drag::Handle(spot, after));
            }
        }
    }
    let anchors = path.subpaths.iter().enumerate().flat_map(|(s, sub)| {
        let points = sub.anchors.iter().enumerate();
        points.map(move |(i, a)| ((s, i), a.point))
    });
    anchors
        .filter(|(_, p)| near(*p))
        .map(|(spot, _)| Drag::Anchor(spot))
        .next()
}

fn press(app: &mut PhotogonApp, view: View, p: Pointer) {
    let at = [p.x, p.y];
    let auto = app.tools.options.shape.auto_add_delete;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let pen = &mut app.tools.pen;
    tab.finish_gesture();
    tab.begin_gesture("Pen Tool");
    let found = pen
        .current(tab)
        .and_then(|path| hit(&path, pen.selected, at, view));
    let selected = pen.selected;
    match found {
        Some(Drag::Anchor((s, i))) => {
            let drawing = pen.drawing;
            let Some(mut path) = pen.open(tab) else {
                return;
            };
            let path = &mut *path;
            let count = path.subpaths[s].anchors.len();
            let open = !path.subpaths[s].closed;
            let current = drawing && s + 1 == path.subpaths.len();
            let mut spot = (s, i);
            if current && i == 0 && count > 1 {
                // Back at the start: the line closes.
                path.subpaths[s].closed = true;
                pen.drawing = false;
                pen.drag = Some(Drag::New(spot));
            } else if current && i + 1 == count {
                // The newest point loses the handle it would go on from.
                let a = &mut path.subpaths[s].anchors[i];
                a.after = a.point;
                pen.drag = Some(if p.alt {
                    Drag::Handle(spot, true)
                } else {
                    Drag::New(spot)
                });
            } else if !drawing && open && count > 1 && (i == 0 || i + 1 == count) && !p.alt {
                spot = resume(path, spot);
                pen.drawing = true;
                pen.drag = None;
            } else if p.alt {
                if let Some(a) = anchor(path, spot) {
                    *a = Anchor::corner(a.point);
                }
                pen.drag = Some(Drag::New(spot));
            } else {
                pen.drag = Some(if auto && selected != Some(spot) {
                    Drag::Doomed(spot)
                } else {
                    Drag::Anchor(spot)
                });
            }
            pen.selected = Some(spot);
            return;
        }
        Some(drag) => {
            pen.drag = Some(drag);
            return;
        }
        None => {}
    }
    if auto && let Some(mut path) = pen.open(tab) {
        let near = path.nearest(at, ON_LINE / view.scale());
        if let Some(near) = near
            && let Some(i) = path.subpaths[near.sub].split(near.segment, near.t)
        {
            pen.selected = Some((near.sub, i));
            pen.drag = Some(Drag::Anchor((near.sub, i)));
            // The line being drawn still goes on from its last point.
            return;
        }
    }
    let ready = pen.drawing
        && pen
            .current(tab)
            .is_some_and(|c| c.subpaths.last().is_some_and(|s| !s.closed));
    if !ready {
        let spot = new_line(app, at);
        app.tools.pen.selected = spot;
        app.tools.pen.drag = spot.map(Drag::New);
        return;
    }
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    if let Some(mut path) = pen.open(tab)
        && let Some(s) = path.subpaths.len().checked_sub(1)
    {
        path.subpaths[s].anchors.push(Anchor::corner(at));
        let spot = (s, path.subpaths[s].anchors.len() - 1);
        pen.selected = Some(spot);
        pen.drag = Some(Drag::New(spot));
    }
}

/// Applies a drag to the path. `at` is where the pointer is.
pub(super) fn apply(path: &mut PenPath, drag: Drag, at: Point, alt: bool) {
    let (Drag::New(spot) | Drag::Anchor(spot) | Drag::Doomed(spot) | Drag::Handle(spot, _)) = drag;
    let Some(a) = anchor(path, spot) else {
        return;
    };
    match drag {
        Drag::New(_) => a.pull(at),
        Drag::Anchor(_) | Drag::Doomed(_) => a.move_to(at),
        // Alt bends one side without moving the other.
        Drag::Handle(_, true) if alt => a.after = at,
        Drag::Handle(_, false) if alt => a.before = at,
        Drag::Handle(_, true) => a.pull(at),
        Drag::Handle(_, false) => a.pull([2.0 * a.point[0] - at[0], 2.0 * a.point[1] - at[1]]),
    }
}

pub fn pointer(app: &mut PhotogonApp, view: View, p: Pointer) {
    if p.phase == Phase::Press {
        press(app, view, p);
        return;
    }
    let at = [p.x, p.y];
    let start = app.tools.anchor;
    // A click that barely moves leaves a corner.
    let pulled = (p.x - start.0).hypot(p.y - start.1) * view.scale() > 3.0;
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    if pulled && let Some(Drag::Doomed(spot)) = pen.drag {
        pen.drag = Some(Drag::Anchor(spot));
    }
    if let Some(drag) = pen.drag.filter(|_| pulled)
        && let Some(mut path) = pen.open(tab)
    {
        apply(&mut path, drag, at, p.alt);
    }
    if p.phase == Phase::Release {
        if let Some(Drag::Doomed((s, i))) = pen.drag
            && let Some(mut path) = pen.open(tab)
        {
            super::pen::drop_anchor(&mut path, (s, i));
            pen.selected = None;
        }
        if !pen.drawing {
            // A line that was just closed is done with.
            let closed = matches!(pen.drag, Some(Drag::New(_)));
            pen.selected = pen.selected.filter(|_| !closed);
        }
        pen.drag = None;
        tab.finish_gesture();
    }
}

/// The picture beside the pointer: what a click would do.
pub fn icon(app: &PhotogonApp, view: View) -> Icon {
    let hint = || {
        let tab = app.tab()?;
        let (x, y) = app.tools.hover?;
        let pen = &app.tools.pen;
        let path = pen.current(tab)?;
        let auto = app.tools.options.shape.auto_add_delete;
        match hit(&path, None, [x, y], view) {
            Some(Drag::Anchor((s, i))) => {
                let current = pen.drawing && s + 1 == path.subpaths.len();
                let ends = i == 0 || i + 1 == path.subpaths[s].anchors.len();
                let plain = current || !path.subpaths[s].closed && ends && !pen.drawing;
                (auto && !plain && pen.selected != Some((s, i))).then_some(Icon::DeleteAnchor)
            }
            Some(_) => None,
            None => path
                .nearest([x, y], ON_LINE / view.scale())
                .filter(|_| auto)
                .map(|_| Icon::AddAnchor),
        }
    };
    hint().unwrap_or(Icon::Pen)
}
