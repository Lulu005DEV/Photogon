//! Lasso, polygonal lasso, magic wand and nudging the outline.

use egui::Context;
use photogon_core::paint::fill::FloodSettings;
use photogon_core::select::{self, SelectOp};
use photogon_core::transform::shift_plane;

use super::selecting::{clip_to_canvas, commit, deselect, operation};
use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// Closes the path being drawn into a selection.
pub fn close_path(app: &mut PhotogonApp, ctx: &Context) {
    let points = std::mem::take(&mut app.tools.points);
    let op = app.tools.path_op;
    let anti_alias = app.tools.options.anti_alias;
    if points.len() >= 3 {
        commit(app, ctx, op, move |doc| {
            select::polygon(&points, doc.canvas(), anti_alias)
        });
    } else if op == SelectOp::Replace {
        deselect(app);
    }
}

pub fn freehand(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    match p.phase {
        Phase::Press => {
            app.tools.path_op = operation(app, p).0;
            app.tools.points = vec![(p.x, p.y)];
        }
        Phase::Drag => {
            let far = app
                .tools
                .points
                .last()
                .is_none_or(|l| (l.0 - p.x).hypot(l.1 - p.y) >= 0.7);
            if far {
                app.tools.points.push((p.x, p.y));
            }
        }
        Phase::Release => close_path(app, ctx),
    }
}

/// Click to place corners; click the first one or double-click to finish.
pub fn polygon(app: &mut PhotogonApp, ctx: &Context, view: View, p: Pointer) {
    match p.phase {
        Phase::Press => {
            if app.tools.points.is_empty() {
                app.tools.path_op = operation(app, p).0;
            }
            let reach = 8.0 / view.scale();
            let closes = app.tools.points.len() >= 3
                && app
                    .tools
                    .points
                    .first()
                    .is_some_and(|f| (f.0 - p.x).hypot(f.1 - p.y) <= reach);
            if closes {
                close_path(app, ctx);
            } else {
                app.tools.points.push((p.x, p.y));
            }
        }
        Phase::Release if p.double && app.tools.points.len() >= 3 => close_path(app, ctx),
        _ => {}
    }
}

pub fn wand(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    if p.phase != Phase::Press {
        return;
    }
    let (op, _) = operation(app, p);
    let seed = (p.x.floor() as i32, p.y.floor() as i32);
    let o = &app.tools.options;
    let settings = FloodSettings {
        sample: o.sample_size.max(1) as u32,
        smooth: o.anti_alias,
        ..o.wand
    };
    app.edit_job(ctx, "Magic Wand", move |doc| {
        select::wand(doc, seed, settings, op, 0.0)
    });
}

/// Arrow keys move the selection outline by whole pixels.
pub fn nudge(app: &mut PhotogonApp, dx: i32, dy: i32) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    if let Some(plane) = tab.doc.selection.clone() {
        tab.edit("Move Selection", |doc| {
            doc.selection = Some(shift_plane(&plane, dx, dy));
            clip_to_canvas(doc);
        });
    }
}
