//! Masks, adjustment layers, clipping, effects and groups.

#![allow(clippy::unwrap_used)]

use photogon_core::adjust::Adjustment;
use photogon_core::color::WHITE;
use photogon_core::composite::{dirty_tiles, flatten, render_display as render, render_tiles};
use photogon_core::doc::{
    DropShadow, LayerEffects, MaskStart, Outline, add_mask, apply_mask, invert_mask,
};
use photogon_core::history::History;
use photogon_core::paint::mask::fill_mask;
use photogon_core::{Document, IRect, Layer, LayerId, LayerKind};

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn square(doc: &mut Document, rect: IRect, color: [u8; 4]) -> LayerId {
    let mut layer = Layer::raster(doc.allocate_id(), "Square");
    layer.write_canvas8(rect, &vec![color; rect.area()]);
    doc.insert_above_active(layer)
}

fn at(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    render(doc, IRect::new(x, y, 1, 1))[0]
}

fn scene() -> (Document, LayerId) {
    let mut doc = Document::new(600, 600, Some(WHITE));
    let id = square(&mut doc, IRect::new(100, 100, 200, 200), RED);
    (doc, id)
}

#[test]
fn masks_hide_invert_apply_and_undo() {
    let (mut doc, id) = scene();
    let mut history = History::default();
    let before = doc.clone();
    assert!(add_mask(&mut doc, id, MaskStart::HideAll));
    assert!(history.commit("Mask", &before, &doc));
    assert_eq!(at(&doc, 150, 150), WHITE);
    assert!(invert_mask(&mut doc, id));
    assert_eq!(at(&doc, 150, 150), RED);
    assert!(history.undo(&mut doc));
    assert!(doc.layer(id).unwrap().mask.is_none());
    assert!(history.redo(&mut doc));
    assert_eq!(at(&doc, 150, 150), WHITE);

    let before = doc.clone();
    assert!(fill_mask(&mut doc, id, 128, 1.0));
    let pink = at(&doc, 150, 150);
    assert!((125..=130).contains(&pink[1]), "{pink:?}");
    history.commit("Fill mask", &before, &doc);
    assert!(apply_mask(&mut doc, id));
    assert_eq!(at(&doc, 150, 150), pink);
}

#[test]
fn adjustment_layers_change_what_is_below_only() {
    let (mut doc, id) = scene();
    let kind = LayerKind::Adjustment(Box::new(Adjustment::Invert));
    let invert = Layer::new(doc.allocate_id(), "Invert", kind);
    let invert = doc.insert_above_active(invert);
    square(&mut doc, IRect::new(400, 400, 50, 50), BLUE);
    assert_eq!(at(&doc, 150, 150), [0, 255, 255, 255]);
    assert_eq!(at(&doc, 20, 20), [0, 0, 0, 255]);
    assert_eq!(at(&doc, 420, 420), BLUE);

    let old = doc.clone();
    doc.layer_mut(invert).unwrap().props.opacity = 0.5;
    assert_eq!(dirty_tiles(Some(&old), &doc).len(), 9);

    // Clipped to the square, it leaves the background alone.
    doc.layer_mut(invert).unwrap().props.opacity = 1.0;
    doc.layer_mut(invert).unwrap().props.clipped = true;
    assert_eq!(at(&doc, 150, 150), [0, 255, 255, 255]);
    assert_eq!(at(&doc, 20, 20), WHITE);
    assert_eq!(doc.below(invert), Some(id));
}

#[test]
fn clipped_layers_stay_inside_the_base() {
    let (mut doc, base) = scene();
    let top = square(&mut doc, IRect::new(200, 200, 200, 200), BLUE);
    doc.layer_mut(top).unwrap().props.clipped = true;
    assert_eq!(at(&doc, 250, 250), BLUE);
    assert_eq!(at(&doc, 150, 150), RED);
    assert_eq!(at(&doc, 350, 350), WHITE);
    doc.layer_mut(base).unwrap().props.visible = false;
    assert_eq!(at(&doc, 250, 250), WHITE);
}

#[test]
fn effects_draw_outside_the_layer_without_tile_seams() {
    let (mut doc, id) = scene();
    let plain = doc.clone();
    doc.layer_mut(id).unwrap().props.effects = LayerEffects {
        drop_shadow: vec![DropShadow::default()],
        stroke: vec![Outline::default()],
        ..LayerEffects::default()
    };
    assert_eq!(at(&doc, 150, 150), RED);
    assert_eq!(at(&doc, 99, 200), [0, 0, 0, 255], "outline");
    let shaded = at(&doc, 302, 305);
    assert!(shaded[0] < 220, "shadow below right: {shaded:?}");
    assert_eq!(at(&doc, 20, 20), WHITE);
    assert!(!dirty_tiles(Some(&plain), &doc).is_empty());

    // Rendering tile by tile matches rendering in one piece.
    let whole = render(&doc, doc.canvas());
    assert_eq!(flatten(&doc), whole);
    let coords = dirty_tiles(None, &doc);
    assert_eq!(render_tiles(&doc, &coords).len(), coords.len());
}

#[test]
fn groups_wrap_and_unwrap() {
    let (mut doc, id) = scene();
    let group = doc.group_layer(id).unwrap();
    assert_eq!(doc.parent_of(id), Some(group));
    assert!(add_mask(&mut doc, group, MaskStart::HideAll));
    assert_eq!(at(&doc, 150, 150), WHITE);
    assert!(doc.ungroup(group));
    assert_eq!(doc.parent_of(id), None);
    assert_eq!(at(&doc, 150, 150), RED);
    assert_eq!(doc.layer_count(), 2);
}

#[test]
fn project_files_keep_masks_adjustments_and_effects() {
    let (mut doc, id) = scene();
    assert!(add_mask(&mut doc, id, MaskStart::HideAll));
    fill_mask(&mut doc, id, 200, 1.0);
    doc.layer_mut(id).unwrap().props.effects.drop_shadow = vec![DropShadow::default()];
    let curve = vec![(0, 0), (128, 200), (255, 255)];
    let all = std::array::from_fn(|_| curve.clone());
    let kind = LayerKind::Adjustment(Box::new(Adjustment::Curves(all)));
    let top = Layer::new(doc.allocate_id(), "Curves", kind);
    let top = doc.insert_above_active(top);
    doc.layer_mut(top).unwrap().props.clipped = true;

    let bytes = photogon_core::io::project::to_bytes(&doc).unwrap();
    let back = photogon_core::io::project::from_bytes(&bytes).unwrap();
    assert!(back.warnings.is_empty());
    assert_eq!(
        back.doc.layer(top).unwrap().props,
        doc.layer(top).unwrap().props
    );
    assert_eq!(
        back.doc.layer(id).unwrap().props,
        doc.layer(id).unwrap().props
    );
    assert_eq!(flatten(&back.doc), flatten(&doc));
}
