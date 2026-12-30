//! Magnetic Lasso: click to start, move along an edge and the line snaps to
//! it; click to fasten, double-click or Enter to close, Backspace to take back
//! the last point, Esc to cancel.

use egui::Context;
use photogon_core::segment::{Image, Lasso, LassoSettings};
use photogon_core::select::{self, SelectOp};

use super::selecting::{commit, deselect, operation};
use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

pub struct Session {
    lasso: Lasso,
    op: SelectOp,
    /// The last pointer position the live segment was traced to.
    last: (i32, i32),
}

fn whole(p: (f32, f32)) -> (i32, i32) {
    (p.0.floor() as i32, p.1.floor() as i32)
}

/// Shows the path so far (and the live segment) as the tool's overlay.
fn show(app: &mut PhotogonApp) {
    app.tools.points = app
        .tools
        .magnetic
        .as_ref()
        .map(|s| s.lasso.outline())
        .unwrap_or_default();
}

pub fn pointer(app: &mut PhotogonApp, ctx: &Context, view: View, p: Pointer) {
    match p.phase {
        Phase::Press => press(app, ctx, view, p),
        Phase::Release if p.double && app.tools.magnetic.is_some() => finish(app, ctx),
        _ => {}
    }
}

fn press(app: &mut PhotogonApp, ctx: &Context, view: View, p: Pointer) {
    let at = whole((p.x, p.y));
    if app.tools.magnetic.is_none() {
        let op = operation(app, p).0;
        let o = &app.tools.options.pick;
        let settings = LassoSettings {
            width: o.lasso_width,
            contrast: o.lasso_contrast as f32 / 100.0,
            frequency: o.lasso_frequency,
        };
        let Some(tab) = app.tab() else {
            return;
        };
        let image = Image::from_doc(&tab.doc, tab.doc.canvas());
        let mut lasso = Lasso::new(&image, settings);
        lasso.start(at);
        app.tools.magnetic = Some(Session {
            lasso,
            op,
            last: at,
        });
        show(app);
        return;
    }
    let reach = 8.0 / view.scale();
    let Some(session) = &mut app.tools.magnetic else {
        return;
    };
    let near_start = session
        .lasso
        .anchors()
        .first()
        .is_some_and(|f| (f.0 as f32 - p.x).hypot(f.1 as f32 - p.y) <= reach);
    if near_start && session.lasso.anchors().len() >= 3 {
        finish(app, ctx);
    } else {
        session.lasso.click(at);
        session.last = at;
        show(app);
    }
}

/// Follows the pointer with the live segment. Called every frame.
pub fn hover(app: &mut PhotogonApp) {
    let Some(at) = app.tools.hover.map(whole) else {
        return;
    };
    let Some(session) = &mut app.tools.magnetic else {
        return;
    };
    if session.last != at {
        session.last = at;
        session.lasso.hover(at);
        show(app);
    }
}

/// Closes the outline into a selection.
pub fn finish(app: &mut PhotogonApp, ctx: &Context) {
    let Some(session) = app.tools.magnetic.take() else {
        return;
    };
    app.tools.points.clear();
    let polygon = session.lasso.close();
    let anti_alias = app.tools.options.anti_alias;
    if polygon.len() >= 3 {
        commit(app, ctx, session.op, move |doc| {
            select::polygon(&polygon, doc.canvas(), anti_alias)
        });
    } else if session.op == SelectOp::Replace {
        deselect(app);
    }
}

pub fn undo_anchor(app: &mut PhotogonApp) {
    if let Some(session) = &mut app.tools.magnetic {
        session.lasso.undo_anchor();
        show(app);
    }
}

pub fn cancel(app: &mut PhotogonApp) {
    app.tools.magnetic = None;
    app.tools.points.clear();
}
