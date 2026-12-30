//! What the shape tools do in their Path and Pixels modes.

use photogon_core::doc::{CombineOp, PenPath, ShapeSpec};
use photogon_core::vector::path_of_shape;
use photogon_core::vector::pen::{PaintAs, paint_shape};
use photogon_core::{LayerId, LayerKind};

use super::{Phase, Pointer, shaping};
use crate::app::PhotogonApp;

/// Puts `new` after the first `kept` subpaths of `path`.
fn extend(path: &mut PenPath, kept: usize, mut new: PenPath, op: CombineOp) {
    path.subpaths.truncate(kept);
    if let Some(first) = new.subpaths.first_mut() {
        first.op = (kept > 0).then_some(op);
    }
    path.subpaths.append(&mut new.subpaths);
}

/// Path mode: the outline goes into the chosen path, or the Work Path.
pub fn path(
    app: &mut PhotogonApp,
    p: Pointer,
    place: impl Fn(&PhotogonApp, &mut ShapeSpec, (f32, f32)),
) {
    let anchor = app.tools.anchor;
    let op = app.tools.options.shape.path_op;
    let name = app.tools.current.step();
    if p.phase == Phase::Press {
        let pen = &mut app.tools.pen;
        let Some(tab) = app.tabs.get_mut(app.current) else {
            return;
        };
        tab.finish_gesture();
        tab.begin_gesture(name);
        pen.leave_shape(tab);
        app.tools.shape_kept = pen.open_or_new(tab).map(|path| path.subpaths.len());
        return;
    }
    let (Some(kept), Some(mut spec)) = (app.tools.shape_kept, shaping::spec(app)) else {
        return;
    };
    place(app, &mut spec, anchor);
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    if let Some(mut path) = pen.open(tab) {
        extend(&mut path, kept, path_of_shape(&spec, (0, 0), ""), op);
    }
    app.tools.drawn = Some((spec.width, spec.height));
    if p.phase == Phase::Release {
        app.tools.drawn = None;
        app.tools.shape_kept = None;
        if spec.width.abs() < 1.0 && spec.height.abs() < 1.0 {
            tab.cancel_gesture();
        } else {
            tab.finish_gesture();
        }
        pen.finish();
    }
}

/// Pixels mode: the finished shape is painted onto the layer it was drawn
/// over and its own layer goes.
pub fn into_pixels(app: &mut PhotogonApp, made: LayerId, under: LayerId) {
    let o = &app.tools.options.shape;
    let how = PaintAs {
        opacity: o.opacity,
        blend: o.blend,
        anti_alias: o.anti_alias,
    };
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let spec = match tab.doc.layer(made).map(|l| &l.props.kind) {
        Some(LayerKind::Shape(s)) => s.as_ref().clone(),
        _ => return tab.cancel_gesture(),
    };
    tab.doc.remove(made);
    tab.doc.active = Some(under);
    if paint_shape(&mut tab.doc, under, &spec, how) {
        tab.finish_gesture();
    } else {
        tab.cancel_gesture();
        app.cannot_paint("shape tool");
    }
}
