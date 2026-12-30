//! The Move tool lines up what it carries: its edges and middle snap to
//! guides, the grid and the rest, and Smart Guides show the alignments.

use photogon_core::select;
use photogon_core::snap::{Targets, layer_rects, smart_align};

use super::moving::Mode;
use crate::app::PhotogonApp;
use crate::workspace::snap::{Moving, REACH};

/// Starts a drag: gathers the lines this move may snap to.
pub fn begin(app: &mut PhotogonApp, mode: Mode, carried: &[photogon_core::LayerId]) {
    app.workspace.snap.clear();
    app.workspace.snap.moving = None;
    let settings = &app.settings.guides;
    let to = settings.active();
    let Some(tab) = app.tabs.get(app.current) else {
        return;
    };
    let rect = match mode {
        Mode::Pixels { .. } => select::bounds(&tab.doc),
        Mode::Layers => carried
            .iter()
            .map(|&id| tab.doc.content_bounds(id))
            .filter(|r| !r.is_empty())
            .reduce(|a, b| a.union(b)),
    };
    let Some(rect) = rect else {
        return;
    };
    let skip: &[_] = if mode == Mode::Layers { carried } else { &[] };
    let targets = Targets::gather(&tab.doc, to, settings.grid, skip);
    let others = if settings.smart_guides {
        let mut rects = layer_rects(&tab.doc, skip);
        rects.push(tab.doc.canvas());
        rects
    } else {
        Vec::new()
    };
    if !targets.is_empty() || !others.is_empty() {
        app.workspace.snap.moving = Some(Moving {
            rect,
            targets,
            others,
        });
    }
}

/// The move `(dx, dy)` pulled onto the nearest line. `free` says which axes
/// may change (Shift locks one).
pub fn adjust(
    app: &mut PhotogonApp,
    scale: f32,
    (dx, dy): (i32, i32),
    free: (bool, bool),
) -> (i32, i32) {
    let snap = &mut app.workspace.snap;
    snap.smart.clear();
    let Some(m) = &snap.moving else {
        return (dx, dy);
    };
    let within = REACH / scale;
    let at = m.rect.translate(dx, dy);
    let (x0, x1) = (at.x as f32, at.right() as f32);
    let (y0, y1) = (at.y as f32, at.bottom() as f32);
    let smart = smart_align(at, &m.others, within);
    let pick = |lines: bool, snapped: Option<f32>, aligned: f32| {
        let mut options: Vec<f32> = snapped.into_iter().collect();
        if lines {
            options.push(aligned);
        }
        options
            .into_iter()
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.0)
    };
    // The lines are found for the position after the pull, so a line on an
    // axis means that axis lines up.
    let has = |vertical: bool| smart.lines.iter().any(|l| l.vertical == vertical);
    let sx = pick(
        has(true),
        m.targets.span(true, x0, x1, within).map(|s| s.by),
        smart.dx,
    );
    let sy = pick(
        has(false),
        m.targets.span(false, y0, y1, within).map(|s| s.by),
        smart.dy,
    );
    let shift = |free: bool, by: f32| if free { by.round() as i32 } else { 0 };
    let (nx, ny) = (dx + shift(free.0, sx), dy + shift(free.1, sy));
    if !m.others.is_empty() {
        let after = m.rect.translate(nx, ny);
        snap.smart = smart_align(after, &m.others, 0.5).lines;
    }
    (nx, ny)
}
