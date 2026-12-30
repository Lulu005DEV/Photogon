//! Adjustment Brush: paints an adjustment (exposure, brightness, saturation
//! or vibrance) onto just the places you brush. It makes an adjustment layer
//! with an empty mask and paints into that mask.

use std::mem::discriminant;

use photogon_core::doc::{MaskStart, add_mask};
use photogon_core::paint::mask::can_paint_mask;
use photogon_core::paint::{BrushSettings, Stroke, StrokeMode};
use photogon_core::{Layer, LayerId, LayerKind};

use super::{Phase, Pointer};
use crate::app::PhotogonApp;

/// The layer being painted into while a stroke is down.
pub struct Session {
    layer: LayerId,
    stroke: Stroke,
}

fn brush_of(app: &PhotogonApp) -> BrushSettings {
    let o = &app.tools.options.pick;
    BrushSettings {
        size: o.adjust_size,
        hardness: o.adjust_hardness,
        ..BrushSettings::default()
    }
}

pub fn pointer(app: &mut PhotogonApp, p: Pointer) {
    let at = (p.x, p.y);
    match p.phase {
        Phase::Press => press(app, p),
        Phase::Drag => {
            if let (Some(session), Some(tab)) =
                (&mut app.tools.adjust, app.tabs.get_mut(app.current))
            {
                session.stroke.line_to(&mut tab.doc, at);
            }
        }
        Phase::Release => {
            if let (Some(mut session), Some(tab)) =
                (app.tools.adjust.take(), app.tabs.get_mut(app.current))
            {
                session.stroke.line_to(&mut tab.doc, at);
                tab.paint_mask(session.layer);
                tab.finish_gesture();
            }
        }
    }
}

fn press(app: &mut PhotogonApp, p: Pointer) {
    let brush = brush_of(app);
    let wanted = app
        .tools
        .options
        .pick
        .adjust_kind
        .adjustment(app.tools.options.pick.adjust_amount);
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    tab.finish_gesture();
    tab.begin_gesture("Adjustment Brush");
    // Keep painting into the active adjustment layer if it is the same kind.
    let reuse = tab.doc.active_layer().and_then(|l| match &l.props.kind {
        LayerKind::Adjustment(a) if discriminant(&**a) == discriminant(&wanted) => Some(l.id),
        _ => None,
    });
    let id = reuse.unwrap_or_else(|| {
        let name = tab
            .doc
            .unique_name(app.tools.options.pick.adjust_kind.label());
        let layer = Layer::new(
            tab.doc.allocate_id(),
            name,
            LayerKind::Adjustment(Box::new(wanted)),
        );
        let id = tab.doc.insert_above_active(layer);
        add_mask(&mut tab.doc, id, MaskStart::HideAll);
        id
    });
    if !can_paint_mask(&tab.doc, id) {
        tab.cancel_gesture();
        return app.notice("That adjustment layer has no mask to paint on.");
    }
    // Alt rubs the adjustment out again.
    let value = if p.alt { 0 } else { 255 };
    let stroke = Stroke::begin(&mut tab.doc, id, StrokeMode::Mask(value), brush, (p.x, p.y));
    app.tools.adjust = stroke.map(|stroke| Session { layer: id, stroke });
    if app.tools.adjust.is_none() {
        tab.cancel_gesture();
    }
}

/// Changes the strength of the adjustment layer being painted, when the
/// Amount slider is moved.
pub fn set_amount(app: &mut PhotogonApp) {
    let o = app.tools.options.pick;
    let wanted = o.adjust_kind.adjustment(o.adjust_amount);
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let Some(id) = tab.doc.active_layer().and_then(|l| match &l.props.kind {
        LayerKind::Adjustment(a) if discriminant(&**a) == discriminant(&wanted) => Some(l.id),
        _ => None,
    }) else {
        return;
    };
    tab.edit("Adjustment Amount", |doc| {
        if let Some(layer) = doc.layer_mut(id) {
            layer.props.kind = LayerKind::Adjustment(Box::new(wanted));
        }
    });
}
