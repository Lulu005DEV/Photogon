//! Delete Anchor Point and Convert Point.

use photogon_core::doc::Anchor;

use super::pen::{Drag, anchor, drop_anchor, tidy};
use super::{Phase, Pointer, pen_draw};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// A click on a point removes it; the line closes over the gap.
pub fn delete(app: &mut PhotogonApp, view: View, p: Pointer) {
    if p.phase != Phase::Press {
        return;
    }
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let spot = match pen
        .current(tab)
        .and_then(|path| pen_draw::hit(&path, None, [p.x, p.y], view))
    {
        Some(Drag::Anchor(spot)) => spot,
        _ => {
            app.status = "Click on a point of the path to remove it.".into();
            return;
        }
    };
    let place = pen.place(tab);
    tab.edit("Delete Anchor Point", |doc| {
        if let Some(mut path) = place.open(doc) {
            drop_anchor(&mut path, spot);
        }
        tidy(doc, place);
    });
    pen.finish();
}

/// A click makes a point a corner, a drag from it pulls out handles, and a
/// dragged handle moves on its own.
pub fn convert(app: &mut PhotogonApp, view: View, p: Pointer) {
    let at = [p.x, p.y];
    let start = app.tools.anchor;
    let pulled = (p.x - start.0).hypot(p.y - start.1) * view.scale() > 3.0;
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    match p.phase {
        Phase::Press => {
            let found = pen
                .current(tab)
                .and_then(|path| pen_draw::hit(&path, pen.selected, at, view));
            let Some(found) = found else {
                pen.selected = None;
                app.status = "Click or drag a point of the path, or one of its handles.".into();
                return;
            };
            tab.finish_gesture();
            tab.begin_gesture("Convert Anchor Point");
            pen.drag = Some(match found {
                Drag::Anchor(spot) => {
                    pen.selected = Some(spot);
                    if let Some(mut path) = pen.open(tab)
                        && let Some(a) = anchor(&mut path, spot)
                    {
                        *a = Anchor::corner(a.point);
                    }
                    Drag::New(spot)
                }
                other => other,
            });
        }
        Phase::Drag | Phase::Release => {
            if let Some(drag) = pen.drag.filter(|_| pulled)
                && let Some(mut path) = pen.open(tab)
            {
                pen_draw::apply(&mut path, drag, at, true);
            }
            if p.phase == Phase::Release && pen.drag.take().is_some() {
                tab.finish_gesture();
            }
        }
    }
}
