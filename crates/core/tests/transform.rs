//! Transforms, image operations, text and shape layers.

#![allow(clippy::unwrap_used)]

use kurbo::Affine;
use photogon_core::doc::{ShapeKind, ShapeSpec, TextSpec};
use photogon_core::select::{self, SelectOp};
use photogon_core::text::FontLibrary;
use photogon_core::transform::{self, Quality, Turn};
use photogon_core::{Document, IRect, Layer, LayerKind};

const RED: [u8; 4] = [200, 10, 10, 255];

fn fonts() -> FontLibrary {
    FontLibrary::new(Vec::new())
}

/// A transparent layer with a red 10×20 block at (5, 5).
fn block() -> Document {
    let mut d = Document::new(100, 80, None);
    let layer = d.active_layer_mut().unwrap();
    layer.write_canvas8(IRect::new(5, 5, 10, 20), &[RED; 200]);
    d
}

fn bounds(d: &Document) -> IRect {
    d.active_layer().unwrap().pixel_bounds()
}

#[test]
fn scaling_and_moving_resample_the_layer() {
    let mut d = block();
    let id = d.active.unwrap();
    let map = Affine::translate((10.0, 0.0)) * Affine::scale(2.0);
    assert!(transform::free_transform(
        &mut d,
        id,
        map,
        Quality::Final,
        &mut fonts()
    ));
    assert_eq!(bounds(&d), IRect::new(20, 10, 20, 40));
    assert_eq!(d.layer(id).unwrap().pixels.get8(30, 30), RED);
}

#[test]
fn flips_and_quarter_turns_are_lossless() {
    let mut d = block();
    let id = d.active.unwrap();
    let mut f = fonts();
    assert!(transform::turn_layer(&mut d, id, Turn::Clockwise, &mut f));
    assert_eq!((bounds(&d).w, bounds(&d).h), (20, 10));
    assert!(transform::turn_layer(
        &mut d,
        id,
        Turn::CounterClockwise,
        &mut f
    ));
    assert_eq!(bounds(&d), IRect::new(5, 5, 10, 20));
    transform::turn_image(&mut d, Turn::Clockwise, &mut f);
    assert_eq!((d.width, d.height), (80, 100));
    assert_eq!(bounds(&d), IRect::new(55, 5, 20, 10));
}

#[test]
fn image_resize_scales_everything() {
    let mut d = block();
    assert!(transform::resize_image(&mut d, 200, 160, &mut fonts()));
    assert_eq!(bounds(&d), IRect::new(10, 10, 20, 40));
}

#[test]
fn a_selection_transforms_only_the_selected_pixels() {
    let mut d = block();
    let id = d.active.unwrap();
    let shape = select::rectangle(IRect::new(5, 5, 10, 10), d.canvas());
    select::apply(&mut d, shape, SelectOp::Replace, 0.0);
    let map = Affine::translate((40.0, 0.0));
    assert!(transform::free_transform(
        &mut d,
        id,
        map,
        Quality::Final,
        &mut fonts()
    ));
    let layer = d.layer(id).unwrap();
    assert_eq!(layer.pixels.get8(8, 8)[3], 0);
    assert_eq!(layer.pixels.get8(48, 8), RED);
    assert_eq!(layer.pixels.get8(8, 20), RED);
    assert_eq!(select::bounds(&d), Some(IRect::new(45, 5, 10, 10)));
}

#[test]
fn shape_and_text_layers_render_and_stay_editable() {
    let mut d = Document::new(300, 200, None);
    let mut f = fonts();
    let spec = ShapeSpec {
        kind: ShapeKind::Ellipse,
        width: 40.0,
        height: 40.0,
        fill: Some(RED),
        stroke: None,
        transform: Affine::translate((10.0, 10.0)).as_coeffs(),
        paint: None,
        stroke_paint: None,
    };
    let id = d.allocate_id();
    d.insert_top(Layer::new(id, "Shape", LayerKind::Shape(Box::new(spec))));
    transform::refresh(&mut d, id, &mut f);
    assert_eq!(d.layer(id).unwrap().pixels.get8(30, 30), RED);
    transform::transform_layer(&mut d, id, Affine::scale(2.0), Quality::Final, &mut f);
    assert_eq!(d.layer(id).unwrap().pixels.get8(60, 60), RED);

    if f.families().is_empty() {
        return;
    }
    let spec = TextSpec {
        text: "Photogon".into(),
        transform: Affine::translate((20.0, 100.0)).as_coeffs(),
        ..TextSpec::default()
    };
    let pixels = f.render(&spec);
    let area = pixels.alpha_bounds();
    assert!(area.w > 60 && area.h > 20, "text has a size: {area:?}");
    assert!(area.y < 100 && area.x >= 18, "sits on the baseline");
}
