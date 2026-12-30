//! Where a new line of the Pen goes, and going on with an old one.

use photogon_core::doc::{Anchor, IDENTITY, PenPath, Point, ShapeKind, ShapeSpec, SubPath};
use photogon_core::{Layer, LayerKind};

use super::pen::{PenState, Spot};
use super::shape_options::{DrawMode, ShapeOptions};
use crate::app::PhotogonApp;
use crate::session::Tab;

/// Makes the path that a new line goes into: the chosen path or the Work
/// Path, the active shape, or a new shape layer.
fn target(pen: &mut PenState, tab: &mut Tab, o: &ShapeOptions, look: ShapeSpec, at: Point) {
    if o.pen_mode == DrawMode::Path {
        pen.leave_shape(tab);
        return;
    }
    tab.vector_of = None;
    pen.off_shape = None;
    if o.combine.is_some() && pen.shape_target(tab).is_some() {
        return;
    }
    let name = tab.doc.unique_name("Shape");
    let id = tab.doc.allocate_id();
    let layer = Layer::new(id, name, LayerKind::Shape(Box::new(look)));
    let id = tab.doc.insert_above_active(layer);
    tab.doc.stand_on_board(id, at.into());
}

/// The look of a shape the Pen draws.
pub(super) fn look(app: &PhotogonApp) -> ShapeSpec {
    let o = &app.tools.options.shape;
    ShapeSpec {
        kind: ShapeKind::Path {
            commands: Vec::new(),
            holes: true,
        },
        fill: o.fill.then_some(app.foreground),
        stroke: o.stroke.then(|| o.stroke_style(o.stroke_color)),
        paint: o.paint.clone(),
        stroke_paint: o.stroke_paint.clone(),
        transform: IDENTITY,
        ..ShapeSpec::default()
    }
}

/// Starts a new line at `at` in the place the options bar asks for.
pub(super) fn new_line(app: &mut PhotogonApp, at: Point) -> Option<Spot> {
    let look = look(app);
    let o = app.tools.options.shape.clone();
    let pen = &mut app.tools.pen;
    let tab = app.tabs.get_mut(app.current)?;
    target(pen, tab, &o, look, at);
    let op = match o.pen_mode {
        DrawMode::Path => o.path_op,
        _ => o.combine.unwrap_or_default(),
    };
    pen.drawing = true;
    let mut path = pen.open_or_new(tab)?;
    path.subpaths.retain(|s| !s.anchors.is_empty());
    let first = path.subpaths.is_empty();
    path.subpaths.push(SubPath {
        anchors: vec![Anchor::corner(at)],
        op: (!first).then_some(op),
        ..SubPath::default()
    });
    Some((path.subpaths.len() - 1, 0))
}

/// Goes on drawing an open line from one of its ends.
pub(super) fn resume(path: &mut PenPath, (s, i): Spot) -> Spot {
    let mut sub = path.subpaths.remove(s);
    if i == 0 {
        sub.anchors.reverse();
        for a in &mut sub.anchors {
            std::mem::swap(&mut a.before, &mut a.after);
        }
    }
    let last = sub.anchors.len() - 1;
    path.subpaths.push(sub);
    (path.subpaths.len() - 1, last)
}
