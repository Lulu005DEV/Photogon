//! The shape tools: drag out a new vector layer, a new part of the active
//! shape layer, an outline in the Paths panel, or pixels.

use photogon_core::doc::{CombineOp, ShapeKind, ShapeSpec};
use photogon_core::vector::combine::{as_part, join};
use photogon_core::{Layer, LayerId, LayerKind};

use super::shape_options::{DrawMode, Sizing};
use super::shape_place::{natural_ratio, place};
use super::{Phase, Pointer, Tool, shape_modes};
use crate::app::PhotogonApp;
use crate::dialogs::{CreateShape, Dialog};

/// The tools that draw shapes.
pub fn draws(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Rectangle
            | Tool::Ellipse
            | Tool::Triangle
            | Tool::Polygon
            | Tool::Line
            | Tool::CustomShape
    )
}

/// What the tool would draw now, or `None` when a custom shape is chosen
/// but missing from the library.
pub fn spec(app: &PhotogonApp) -> Option<ShapeSpec> {
    let o = &app.tools.options.shape;
    let tool = app.tools.current;
    let line = tool == Tool::Line;
    let kind = match tool {
        Tool::Ellipse => ShapeKind::Ellipse,
        Tool::Line if o.arrows.start || o.arrows.end => ShapeKind::Arrow { heads: o.arrows },
        Tool::Line => ShapeKind::Line,
        Tool::Polygon if o.star_ratio < 0.995 => ShapeKind::Star {
            points: o.sides,
            ratio: o.star_ratio,
            radius: o.radius,
            smooth: o.star_smooth,
        },
        Tool::Polygon => ShapeKind::Polygon {
            sides: o.sides,
            radius: o.radius,
        },
        Tool::Triangle => ShapeKind::Triangle { radius: o.radius },
        Tool::CustomShape => ShapeKind::Custom {
            commands: app.shapes.commands(&o.custom)?,
        },
        _ => ShapeKind::Rectangle { radius: o.radius },
    };
    // A line is only its stroke, drawn in the foreground colour unless a
    // stroke colour is switched on.
    let ink = if line && !o.stroke {
        app.foreground
    } else {
        o.stroke_color
    };
    Some(ShapeSpec {
        kind,
        fill: o.fill.then_some(app.foreground).filter(|_| !line),
        stroke: (o.stroke || line).then(|| o.stroke_style(ink)),
        paint: o.paint.clone(),
        stroke_paint: o.stroke_paint.clone().filter(|_| o.stroke),
        ..ShapeSpec::default()
    })
}

/// The shape layer a combine mode adds to, with its description and offset.
fn base_of(app: &PhotogonApp) -> Option<(LayerId, ShapeSpec, (i32, i32))> {
    let layer = app.tab()?.doc.active_layer()?;
    match &layer.props.kind {
        LayerKind::Shape(s) => Some((layer.id, s.as_ref().clone(), layer.props.offset)),
        _ => None,
    }
}

fn press(app: &mut PhotogonApp, op: Option<CombineOp>, at: (f32, f32)) {
    let Some(spec) = spec(app) else {
        app.status = "Choose a custom shape in the options bar first.".into();
        return;
    };
    let (name, step) = (app.tools.current.label(), app.tools.current.step());
    let base = op.and_then(|_| base_of(app));
    if op.is_some() && base.is_none() {
        app.status = "Combining needs a shape layer to be selected.".into();
        return;
    }
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let under = tab.doc.active;
    tab.finish_gesture();
    tab.begin_gesture(step);
    let id = match &base {
        Some((id, ..)) => *id,
        None => {
            let name = tab.doc.unique_name(name);
            let id = tab.doc.allocate_id();
            let kind = LayerKind::Shape(Box::new(spec));
            let id = tab.doc.insert_above_active(Layer::new(id, name, kind));
            tab.doc.stand_on_board(id, at);
            id
        }
    };
    app.tools.shape_base = base.map(|(_, s, o)| (s, o));
    app.tools.shape_layer = Some(id);
    app.tools.shape_under = under;
}

pub fn pointer(app: &mut PhotogonApp, p: Pointer) {
    let mode = app.tools.options.shape.mode;
    if mode == DrawMode::Path {
        return shape_modes::path(app, p, |app, spec, anchor| {
            let natural = natural_ratio(app);
            place(&app.tools.options.shape, spec, anchor, p, natural);
        });
    }
    let anchor = app.tools.anchor;
    // Pixels are painted as they come; only shape layers are combined.
    let op = app
        .tools
        .options
        .shape
        .combine
        .filter(|_| mode == DrawMode::Shape);
    let natural = natural_ratio(app);
    if p.phase == Phase::Press {
        press(app, op, (p.x, p.y));
        return;
    }
    let Some(id) = app.tools.shape_layer else {
        return;
    };
    let fresh = spec(app);
    let base = app.tools.shape_base.clone();
    let o = app.tools.options.shape.clone();
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let mut drawn = (0.0, 0.0);
    if let Some(layer) = tab.doc.layer_mut(id)
        && let LayerKind::Shape(current) = &mut layer.props.kind
    {
        match (base, op, fresh) {
            (Some((base, offset)), Some(op), Some(mut part)) => {
                place(&o, &mut part, anchor, p, natural);
                drawn = (part.width, part.height);
                **current = join(&base, offset, as_part(&part, (0, 0), op));
                layer.props.offset = (0, 0);
            }
            _ => {
                place(&o, current, anchor, p, natural);
                drawn = (current.width, current.height);
            }
        }
        tab.doc.redraw_shape(id);
    }
    app.tools.drawn = Some(drawn);
    if p.phase == Phase::Release {
        let moved = (p.x - anchor.0).hypot(p.y - anchor.1);
        release(app, mode, moved < 1.0 && o.sizing != Sizing::Fixed);
    }
}

fn release(app: &mut PhotogonApp, mode: DrawMode, tiny: bool) {
    app.tools.drawn = None;
    let id = app.tools.shape_layer.take();
    app.tools.shape_base = None;
    let under = app.tools.shape_under.take();
    let at = app.tools.anchor;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    if tiny {
        tab.cancel_gesture();
        if app.tools.current != Tool::Line {
            app.dialog = Some(Dialog::CreateShape(CreateShape::new(app, at)));
        }
        return;
    }
    if mode == DrawMode::Pixels
        && let (Some(id), Some(under)) = (id, under)
    {
        return shape_modes::into_pixels(app, id, under);
    }
    tab.finish_gesture();
}

/// Draws the current tool's shape `w` by `h` with its corner at `at`, as if
/// it had been dragged out: what the Create dialog does.
pub fn create(app: &mut PhotogonApp, at: (f32, f32), w: f32, h: f32) {
    let step = |app: &mut PhotogonApp, phase: Phase, x: f32, y: f32| {
        pointer(app, Pointer::at(phase, x, y));
    };
    let sizing = std::mem::take(&mut app.tools.options.shape.sizing);
    let centered = std::mem::take(&mut app.tools.options.shape.from_center);
    app.tools.anchor = at;
    step(app, Phase::Press, at.0, at.1);
    step(app, Phase::Drag, at.0 + w, at.1 + h);
    step(app, Phase::Release, at.0 + w, at.1 + h);
    app.tools.options.shape.sizing = sizing;
    app.tools.options.shape.from_center = centered;
}
