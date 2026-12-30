#![allow(clippy::unwrap_used)]

use super::*;
use crate::color::WHITE;
use crate::composite::render_display;
use crate::doc::{ColorOverlay, MaskStart, add_mask};
use crate::geom::IRect;

fn with(doc: &mut Document, name: &str, filled: bool) -> LayerId {
    let mut layer = Layer::raster(doc.allocate_id(), name);
    if filled {
        let area = IRect::new(10, 10, 200, 120);
        let px = vec![[0.2, 0.5, 0.8, 1.0]; area.area()];
        layer.pixels.write_rect(area, &px);
    }
    doc.insert_top(layer)
}

#[test]
fn hidden_and_empty_layers_go_and_one_always_stays() {
    let mut doc = Document::new(600, 400, Some(WHITE));
    let kept = with(&mut doc, "Kept", true);
    let hidden = with(&mut doc, "Hidden", true);
    with(&mut doc, "Empty", false);
    doc.layer_mut(hidden).unwrap().props.visible = false;
    assert_eq!(doc.remove_empty(), 1);
    assert_eq!(doc.remove_hidden(), 1);
    assert_eq!((doc.layer_count(), doc.layer(kept).is_some()), (2, true));
    let mut one = Document::new(600, 400, None);
    assert_eq!(one.remove_empty(), 0, "the last layer stays");
}

#[test]
fn masks_and_styles_become_pixels() {
    let mut doc = Document::new(600, 400, Some(WHITE));
    let id = with(&mut doc, "Layer", true);
    let mut half = crate::tile::Plane::new(0);
    let left = IRect::new(0, 0, 100, 400);
    half.write_rect(left, &vec![255; left.area()]);
    doc.selection = Some(half);
    assert!(add_mask(&mut doc, id, MaskStart::RevealSelection));
    doc.selection = None;
    let layer = doc.layer_mut(id).unwrap();
    layer.props.effects.color_overlay = vec![ColorOverlay::default()];
    let before = render_display(&doc, doc.canvas());
    assert_eq!(doc.flatten_masks(), 1);
    assert!(doc.layer(id).unwrap().mask.is_none());
    assert_eq!(render_display(&doc, doc.canvas()), before);
    assert_eq!(doc.flatten_styles(), 1);
    assert!(doc.layer(id).unwrap().props.effects.is_empty());
    assert_eq!(render_display(&doc, doc.canvas()), before);
}
