//! The line of a text layer as a path that the path tools can change.

use photogon_core::doc::{PenPath, TextSpec};
use photogon_core::vector::pen_of;
use photogon_core::{Document, Layer, LayerId, LayerKind};

use super::path_place::{Place, active_shape};
use crate::session::Tab;

/// The active layer, if it is a shape or a text on a line, whose outline or
/// line the path tools change.
pub(super) fn active_outline(tab: &Tab) -> Option<LayerId> {
    let layer = tab.doc.active_layer()?;
    let line = matches!(&layer.props.kind, LayerKind::Text(t) if t.on_path.is_some());
    let line = line && !layer.props.locks.pixels;
    active_shape(tab).or(line.then_some(layer.id))
}

/// The line of a text, in canvas coordinates.
pub(super) fn text_line(layer: &Layer, spec: &TextSpec) -> Option<PenPath> {
    let line = spec.on_path.as_ref()?;
    let name = format!("{} Text Path", layer.props.name);
    let mut path = pen_of(&name, &line.commands);
    let map = super::text::to_canvas(layer, spec);
    path.map(|p| {
        let q = map * kurbo::Point::new(f64::from(p[0]), f64::from(p[1]));
        [q.x as f32, q.y as f32]
    });
    Some(path)
}

/// Gives a text layer another line. False if it is not text on one. The text
/// itself is drawn again by [`redraw`].
pub(super) fn set_text_line(doc: &mut Document, id: LayerId, path: &PenPath) -> bool {
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    let (dx, dy) = layer.props.offset;
    let LayerKind::Text(spec) = &mut layer.props.kind else {
        return false;
    };
    let by = kurbo::Affine::translate((f64::from(dx), f64::from(dy)));
    let map = by * kurbo::Affine::new(spec.transform);
    let Some(line) = &mut spec.on_path else {
        return false;
    };
    if map.determinant().abs() > 1e-9 {
        let (mut path, back) = (path.clone(), map.inverse());
        path.map(|p| {
            let q = back * kurbo::Point::new(f64::from(p[0]), f64::from(p[1]));
            [q.x as f32, q.y as f32]
        });
        line.commands = path.commands();
    }
    true
}

/// Draws the text of the active layer again after its line was changed.
pub fn redraw(app: &mut crate::app::PhotogonApp) {
    let line = app.tab().and_then(|t| match app.tools.pen.place(t) {
        Place::Shape(id) => Some(id),
        _ => None,
    });
    if let Some(id) = line.filter(|&id| super::spec_of(app, id).is_some()) {
        super::update_text(app, id, |_| {});
    }
}
