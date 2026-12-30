//! Alt+Backspace and Ctrl+Backspace on a layer made of a description: text,
//! shapes and solid fills take the color themselves and stay editable.

use photogon_core::LayerKind;
use photogon_core::color::Rgba8;
use photogon_core::doc::CharStyle;
use photogon_core::fill::Fill;
use photogon_core::transform::refresh;

use crate::app::PhotogonApp;

/// Gives the active layer the color. False when it is not such a layer.
pub(super) fn recolor(app: &mut PhotogonApp, color: Rgba8) -> bool {
    let fonts = app.fonts.clone();
    let Some(tab) = app.tab_mut() else {
        return false;
    };
    let Some(id) = tab.doc.active_layer().map(|l| l.id) else {
        return false;
    };
    let takes = tab.doc.layer(id).is_some_and(|l| {
        !l.props.locks.pixels
            && match &l.props.kind {
                LayerKind::Text(_) | LayerKind::Shape(_) => true,
                LayerKind::Fill(fill) => matches!(**fill, Fill::Solid(_)),
                _ => false,
            }
    });
    if !takes {
        return false;
    }
    tab.edit("Fill", |doc| {
        let Some(layer) = doc.layer_mut(id) else {
            return;
        };
        match &mut layer.props.kind {
            LayerKind::Text(spec) => spec.style_all(&CharStyle {
                color: Some(color),
                ..CharStyle::default()
            }),
            LayerKind::Shape(spec) => (spec.fill, spec.paint) = (Some(color), None),
            LayerKind::Fill(fill) => {
                **fill = Fill::Solid(color);
                return;
            }
            _ => return,
        }
        refresh(doc, id, &mut fonts.library());
    });
    true
}
