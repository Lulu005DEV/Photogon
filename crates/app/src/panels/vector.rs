//! Properties of the active text or shape layer.

use egui::Ui;
use photogon_core::doc::ShapeSpec;
use photogon_core::{LayerId, LayerKind};

use super::type_fields::Measure;
use super::{shape_props, text};
use crate::app::PhotogonApp;
use crate::color_picker::color_box;
use crate::tools::text_format::{self, Change};

pub fn update_shape(app: &mut PhotogonApp, id: LayerId, spec: ShapeSpec) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    tab.begin_gesture("Edit Shape");
    if let Some(layer) = tab.doc.layer_mut(id)
        && !layer.props.locks.pixels
    {
        layer.props.kind = LayerKind::Shape(Box::new(spec));
        tab.doc.redraw_shape(id);
    }
}

/// Extra rows below the basic layer properties.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some((id, offset, kind)) = app
        .tab()
        .and_then(|t| t.doc.active_layer())
        .map(|l| (l.id, l.props.offset, l.props.kind.clone()))
    else {
        return;
    };
    match kind {
        LayerKind::Text(_) => {
            ui.separator();
            let Some(shown) = text_format::shown(app) else {
                return;
            };
            let fonts = app.fonts.clone();
            let mut view = shown.view.clone();
            text::stacked(ui, "layer", &mut view, &fonts, Measure::of(app));
            ui.horizontal(|ui| {
                ui.label("Text color");
                color_box(ui, "Text color", &mut view.color);
            });
            text_format::apply(app, Some(id), &Change::between(&shown.view, &view));
        }
        LayerKind::Shape(mut spec) => {
            ui.separator();
            if shape_props::controls(ui, &mut spec, offset) {
                update_shape(app, id, *spec.clone());
            }
            let line = spec.is_line();
            ui.horizontal_wrapped(|ui| crate::tools::shape_looks::show(app, ui, line));
        }
        _ => {}
    }
}
