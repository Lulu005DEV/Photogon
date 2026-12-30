//! The other Pen tools: Freeform Pen, Curvature Pen and Add Anchor Point.

use photogon_core::doc::{Anchor, PenPath, fit_stroke};

use super::path_hit::anchor_at;
use super::pen::{REACH, Spot, anchor};
use super::pen_start::new_line;
use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// The pointer has travelled far enough from where it went down that this is
/// a drag and not a click.
fn pulled(app: &PhotogonApp, view: View, at: [f32; 2]) -> bool {
    let start = app.tools.anchor;
    (at[0] - start.0).hypot(at[1] - start.1) * view.scale() > 3.0
}

fn begin(app: &mut PhotogonApp, label: &'static str) {
    if let Some(tab) = app.tab_mut() {
        tab.finish_gesture();
        tab.begin_gesture(label);
    }
}

/// Drag to draw; the stroke is fitted with curves as it goes. Ending close
/// to where it began closes the path.
pub fn freeform(app: &mut PhotogonApp, view: View, p: Pointer) {
    let at = [p.x, p.y];
    let scale = view.scale();
    if p.phase == Phase::Press {
        begin(app, "Freeform Pen");
        new_line(app, at);
        app.tools.pen.drawing = false;
        app.tools.pen.trace = vec![at];
        return;
    }
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let Some(mut path) = pen.open(tab) else {
        return;
    };
    let moved = pen
        .trace
        .last()
        .is_none_or(|l| (l[0] - at[0]).hypot(l[1] - at[1]) * scale >= 1.5);
    if moved {
        pen.trace.push(at);
    }
    let release = p.phase == Phase::Release;
    if (moved || release)
        && let Some(sub) = path.subpaths.last_mut()
    {
        sub.anchors = fit_stroke(&pen.trace, f64::from(2.5 / scale));
        if release {
            let (first, last) = (pen.trace[0], at);
            let near = (first[0] - last[0]).hypot(first[1] - last[1]) * scale <= 10.0;
            if near && sub.anchors.len() > 2 {
                // The last point is where the first is; merge the two.
                if let Some(end) = sub.anchors.pop() {
                    sub.anchors[0].before = end.before;
                }
                sub.closed = true;
            }
        }
    }
    if release {
        if path.subpaths.last().is_some_and(|s| s.anchors.len() < 2) {
            path.subpaths.pop();
        }
        pen.trace.clear();
        drop(path);
        tab.finish_gesture();
    }
}

fn reflow(path: &mut PenPath, flowing: &[Spot]) {
    for (s, sub) in path.subpaths.iter_mut().enumerate() {
        sub.flow(|i| flowing.contains(&(s, i)));
    }
}

/// Click to add points that flow into a smooth curve. Alt-click or
/// double-click a point to switch it between smooth and corner; click the
/// first point to close the path.
pub fn curvature(app: &mut PhotogonApp, view: View, p: Pointer) {
    let at = [p.x, p.y];
    let reach = REACH / view.scale();
    let pulled = pulled(app, view, at);
    if p.phase == Phase::Press {
        begin(app, "Curvature Pen");
        let hit = app
            .tab()
            .and_then(|t| app.tools.pen.current(t))
            .and_then(|path| anchor_at(&path, at, reach));
        let going = app
            .tab()
            .and_then(|t| app.tools.pen.current(t))
            .is_some_and(|p| p.subpaths.last().is_some_and(|s| !s.closed));
        if hit.is_none() && !(app.tools.pen.drawing && going) {
            let spot = new_line(app, at);
            let pen = &mut app.tools.pen;
            pen.flowing.extend(spot);
            (pen.selected, pen.moving) = (spot, spot);
            return;
        }
        let pen = &mut app.tools.pen;
        let Some(tab) = app.tabs.get_mut(app.current) else {
            return;
        };
        let Some(mut path) = pen.open(tab) else {
            return;
        };
        let path = &mut *path;
        match hit {
            Some(spot @ (s, i)) => {
                let open = pen.drawing && s + 1 == path.subpaths.len();
                if open && i == 0 && path.subpaths[s].anchors.len() > 2 {
                    path.subpaths[s].closed = true;
                    pen.finish();
                } else if p.alt || p.double {
                    if pen.flowing.contains(&spot) {
                        pen.flowing.retain(|&f| f != spot);
                        if let Some(a) = anchor(path, spot) {
                            *a = Anchor::corner(a.point);
                        }
                    } else {
                        pen.flowing.push(spot);
                    }
                } else {
                    pen.moving = Some(spot);
                }
                pen.selected = Some(spot);
            }
            None => {
                let Some(s) = path.subpaths.len().checked_sub(1) else {
                    return;
                };
                path.subpaths[s].anchors.push(Anchor::corner(at));
                let spot = (s, path.subpaths[s].anchors.len() - 1);
                pen.flowing.push(spot);
                pen.selected = Some(spot);
                pen.moving = Some(spot);
            }
        }
        reflow(path, &pen.flowing);
        return;
    }
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let flowing = pen.flowing.clone();
    if let Some(spot) = pen.moving
        && pulled
        && let Some(mut path) = pen.open(tab)
    {
        if let Some(a) = anchor(&mut path, spot) {
            a.move_to(at);
        }
        reflow(&mut path, &flowing);
    }
    if p.phase == Phase::Release {
        pen.moving = None;
        tab.finish_gesture();
    }
}

/// Click on a segment to put a new point there, which can be dragged.
pub fn add_anchor(app: &mut PhotogonApp, view: View, p: Pointer) {
    let at = [p.x, p.y];
    let reach = REACH / view.scale();
    let pulled = pulled(app, view, at);
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    if p.phase == Phase::Press {
        tab.finish_gesture();
        tab.begin_gesture("Add Anchor Point");
        let Some(mut path) = pen.open(tab) else {
            app.status = "Draw a path first.".into();
            return;
        };
        let Some(near) = path.nearest(at, reach) else {
            app.status = "Click on a segment of the path to add a point there.".into();
            return;
        };
        if let Some(i) = path.subpaths[near.sub].split(near.segment, near.t) {
            pen.selected = Some((near.sub, i));
            pen.moving = Some((near.sub, i));
        }
        return;
    }
    if let Some(spot) = pen.moving
        && pulled
        && let Some(mut path) = pen.open(tab)
        && let Some(a) = anchor(&mut path, spot)
    {
        a.move_to(at);
    }
    if p.phase == Phase::Release {
        pen.moving = None;
        tab.finish_gesture();
    }
}
