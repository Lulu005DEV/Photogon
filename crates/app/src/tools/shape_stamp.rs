//! Making a shape layer from a custom shape dropped on the picture.

use photogon_core::Layer;
use photogon_core::doc::{LayerKind, ShapeKind, ShapeSpec};
use photogon_core::vector::drawn_shape;

use crate::app::PhotogonApp;

/// Adds `name` as a shape layer with its middle at `at` (canvas pixels), a
/// third as big as the picture, in the foreground colour. False if there is
/// no such shape.
pub fn stamp(app: &mut PhotogonApp, name: &str, at: (f32, f32)) -> bool {
    let color = app.foreground;
    let Some((commands, aspect)) = app
        .shapes
        .find(name)
        .map(|s| (s.commands.clone(), s.aspect.max(0.05)))
    else {
        return false;
    };
    let Some(tab) = app.tab_mut() else {
        return false;
    };
    let side = tab.doc.width.min(tab.doc.height) as f32 / 3.0;
    let (w, h) = if aspect >= 1.0 {
        (side, side / aspect)
    } else {
        (side * aspect, side)
    };
    let (w, h) = (w.max(4.0).round(), h.max(4.0).round());
    let (x, y) = ((at.0 - w / 2.0).round(), (at.1 - h / 2.0).round());
    let spec = ShapeSpec {
        kind: ShapeKind::Custom { commands },
        fill: Some(color),
        stroke: None,
        width: w,
        height: h,
        transform: [1.0, 0.0, 0.0, 1.0, f64::from(x), f64::from(y)],
        ..ShapeSpec::default()
    };
    tab.edit("Shape", |doc| {
        let title = doc.unique_name(name);
        let pixels = drawn_shape(doc, &spec);
        let kind = LayerKind::Shape(Box::new(spec));
        let mut layer = Layer::new(doc.allocate_id(), title, kind);
        layer.pixels = pixels;
        let id = doc.insert_above_active(layer);
        doc.stand_on_board(id, at);
    });
    true
}
