//! Bends meet text, shapes, several layers and selections.

#![allow(clippy::unwrap_used)]

use photogon_core::doc::{ShapeKind, ShapeSpec};
use photogon_core::select::{self, SelectOp};
use photogon_core::text::FontLibrary;
use photogon_core::transform::{self, Deform, Quality, quad_mesh};
use photogon_core::{Document, IRect, Layer, LayerKind};

const RED: [u8; 4] = [200, 10, 10, 255];

fn fonts() -> FontLibrary {
    FontLibrary::new(Vec::new())
}

/// A transparent document with a red `w` × `h` block at (`x`, `y`).
fn block(x: i32, y: i32, w: i32, h: i32) -> Document {
    let mut d = Document::new(200, 150, None);
    let n = (w * h) as usize;
    d.active_layer_mut()
        .unwrap()
        .write_canvas8(IRect::new(x, y, w, h), &vec![RED; n]);
    d
}

fn alpha(d: &Document, x: i32, y: i32) -> u8 {
    d.active_layer().unwrap().pixels.get8(x, y)[3]
}

fn apply(d: &mut Document, map: impl Into<Deform>, quality: Quality) {
    let id = d.active.unwrap();
    assert!(transform::free_transform(d, id, map, quality, &mut fonts()));
}

#[test]
fn text_and_shape_layers_are_rasterized_by_a_mesh_but_not_by_an_affine_map() {
    let mut d = Document::new(200, 150, None);
    let spec = ShapeSpec {
        kind: ShapeKind::Rectangle { radius: 0.0 },
        width: 60.0,
        height: 40.0,
        fill: Some(RED),
        ..ShapeSpec::default()
    };
    let id = d.allocate_id();
    d.insert_top(Layer::new(id, "S", LayerKind::Shape(Box::new(spec))));
    transform::refresh(&mut d, id, &mut fonts());
    d.active = Some(id);
    let shift = kurbo::Affine::translate((10.0, 10.0));
    apply(&mut d, shift, Quality::Final);
    assert!(matches!(
        d.layer(id).unwrap().props.kind,
        LayerKind::Shape(_)
    ));
    let to = [(30.0, 10.0), (70.0, 10.0), (70.0, 50.0), (10.0, 50.0)];
    let mesh = quad_mesh(IRect::new(10, 10, 60, 40), &to, 8).unwrap();
    apply(&mut d, mesh, Quality::Final);
    assert!(matches!(d.layer(id).unwrap().props.kind, LayerKind::Raster));
}

#[test]
fn several_layers_move_together_and_the_selection_moves_once() {
    let mut d = block(10, 10, 20, 20);
    let first = d.active.unwrap();
    let second = d.allocate_id();
    d.insert_top(Layer::new(second, "Two", LayerKind::Raster));
    d.layer_mut(second)
        .unwrap()
        .write_canvas8(IRect::new(50, 10, 20, 20), &[RED; 400]);
    let all = select::rectangle(IRect::new(0, 0, 100, 100), d.canvas());
    select::apply(&mut d, all, SelectOp::Replace, 0.0);
    let map = kurbo::Affine::translate((0.0, 30.0));
    assert!(transform::free_transform_all(
        &mut d,
        &[first, second],
        map,
        Quality::Final,
        &mut fonts()
    ));
    for id in [first, second] {
        let b = d.layer(id).unwrap().pixel_bounds();
        assert_eq!(b.y, 40, "{b:?}");
    }
    let sel = select::bounds(&d).unwrap();
    assert_eq!(sel.y, 30, "moved by 30, not 60: {sel:?}");
}

#[test]
fn only_the_outline_of_a_selection_can_be_moved() {
    let mut d = block(10, 10, 20, 20);
    let r = select::rectangle(IRect::new(10, 10, 20, 20), d.canvas());
    select::apply(&mut d, r, SelectOp::Replace, 0.0);
    let map = kurbo::Affine::translate((40.0, 0.0));
    assert!(transform::transform_selection(&mut d, map, Quality::Final));
    assert_eq!(select::bounds(&d).unwrap().x, 50);
    assert_eq!(alpha(&d, 15, 15), 255, "the pixels did not move");
}

#[test]
fn nearest_keeps_hard_edges_and_bicubic_does_not_overshoot() {
    let mut a = block(0, 0, 10, 10);
    let mut b = block(0, 0, 10, 10);
    let map = kurbo::Affine::scale(2.35);
    apply(&mut a, map, Quality::Nearest);
    apply(&mut b, map, Quality::Bicubic);
    let band = |d: &Document| -> Vec<u8> { (0..30).map(|x| alpha(d, x, 12)).collect() };
    assert!(
        band(&a).iter().all(|&v| v == 0 || v == 255),
        "{:?}",
        band(&a)
    );
    assert!(
        band(&b).iter().any(|&v| v > 0 && v < 255),
        "edge is smoothed"
    );
    // Red stays red through the smoothing: no darkening halo at the edge.
    let edge = d_pixel(&b, 23, 12);
    assert!(edge[3] == 0 || edge[0] >= 190, "{edge:?}");
}

fn d_pixel(d: &Document, x: i32, y: i32) -> [u8; 4] {
    d.active_layer().unwrap().pixels.get8(x, y)
}

#[test]
fn a_layer_mask_is_bent_with_its_layer() {
    // What the viewer sees, with masks applied.
    let shown = |d: &Document, x: i32, y: i32| {
        photogon_core::composite::render_display(d, IRect::new(x, y, 1, 1))[0][3]
    };
    let mut d = block(40, 30, 80, 60);
    // Visible only on the left half of the block.
    let mut mask = photogon_core::Plane::new(0u8);
    for y in 30..90 {
        for x in 40..80 {
            mask.set(x, y, 255);
        }
    }
    d.active_layer_mut().unwrap().mask = Some(mask);
    assert_eq!(shown(&d, 100, 60), 0);
    // Stretch the block to twice its width, from the left.
    let q = [(40.0, 30.0), (200.0, 30.0), (200.0, 90.0), (40.0, 90.0)];
    let mesh = quad_mesh(IRect::new(40, 30, 80, 60), &q, 16).unwrap();
    apply(&mut d, mesh, Quality::Final);
    // The visible half now reaches to about x = 120, and the hidden half
    // is still hidden.
    assert_eq!(shown(&d, 100, 60), 255, "left half, stretched");
    assert_eq!(shown(&d, 160, 60), 0, "right half stays hidden");
}

#[test]
fn bends_work_in_sixteen_bit_and_float_documents() {
    use photogon_core::depth::Depth;
    for depth in [Depth::Sixteen, Depth::Float] {
        let mut d = block(40, 30, 80, 60);
        assert!(d.set_depth(depth));
        let q = [(60.0, 30.0), (100.0, 30.0), (120.0, 90.0), (40.0, 90.0)];
        let mesh = quad_mesh(IRect::new(40, 30, 80, 60), &q, 16).unwrap();
        apply(&mut d, mesh, Quality::Bicubic);
        assert_eq!(d.active_layer().unwrap().pixels.depth(), depth);
        assert_eq!(alpha(&d, 45, 32), 0, "{depth:?}: the top corner moved in");
        assert_eq!(alpha(&d, 80, 60), 255, "{depth:?}: the middle is solid");
        assert_eq!(
            alpha(&d, 45, 88),
            255,
            "{depth:?}: the bottom is where it was"
        );
    }
}
