//! Smart objects that are bent, filtered through a mask, reset and taken
//! apart again.

#![allow(clippy::unwrap_used)]

use photogon_core::adjust::Adjustment;
use photogon_core::composite::render_display;
use photogon_core::doc::{Bend, SmartSpec, SmartWork};
use photogon_core::filter::Filter;
use photogon_core::history::History;
use photogon_core::io::project;
use photogon_core::text::FontLibrary;
use photogon_core::transform::{Quality, quad_mesh, transform_layer};
use photogon_core::{Document, IRect, Layer, LayerId, LayerKind, Plane};

/// A 40 x 40 red square with a green right half at 20, 20 on 100 x 100.
fn square() -> (Document, LayerId) {
    let mut doc = Document::empty(100, 100);
    let mut layer = Layer::raster(doc.allocate_id(), "Square");
    for y in 20..60 {
        for x in 20..60 {
            let c = if x < 40 {
                [255, 0, 0, 255]
            } else {
                [0, 255, 0, 255]
            };
            layer.pixels.set8(x, y, c);
        }
    }
    let id = doc.insert_top(layer);
    doc.active = Some(id);
    assert!(doc.convert_to_smart(id));
    (doc, id)
}

fn spec(doc: &Document, id: LayerId) -> &SmartSpec {
    match &doc.layer(id).unwrap().props.kind {
        LayerKind::Smart(s) => s,
        _ => panic!("no smart object"),
    }
}

fn at(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    render_display(doc, IRect::new(x, y, 1, 1))[0]
}

fn bend(doc: &mut Document, id: LayerId, to: [(f64, f64); 4]) {
    let from = doc.layer(id).unwrap().pixel_bounds();
    let mesh = quad_mesh(from, &to, 24).unwrap();
    transform_layer(
        doc,
        id,
        mesh,
        Quality::Automatic,
        &mut FontLibrary::new(Vec::new()),
    );
}

#[test]
fn bending_there_and_back_is_as_sharp_as_the_original() {
    let (mut doc, id) = square();
    let before = doc.layer(id).unwrap().pixels.clone();
    // Down to a small slanted patch, then back to the square it was.
    bend(
        &mut doc,
        id,
        [(20.0, 20.0), (30.0, 24.0), (30.0, 34.0), (20.0, 30.0)],
    );
    assert!(doc.is_smart(id), "still a smart object");
    assert!(matches!(spec(&doc, id).bend, Some(Bend::Points { .. })));
    let small = IRect::new(20, 20, 10, 14);
    assert_eq!(doc.layer(id).unwrap().pixel_bounds(), small);
    // The patch lies slantwise in its box, so the way back is its opposite.
    assert!(doc.edit_smart(id, |s| s.bend = None));
    let now = &doc.layer(id).unwrap().pixels;
    let all = before.alpha_bounds();
    assert_eq!(now.read_rect(all), before.read_rect(all));
}

#[test]
fn reset_transform_gives_the_size_of_the_original() {
    let (mut doc, id) = square();
    let map = kurbo::Affine::rotate_about(0.5, (40.0, 40.0))
        * kurbo::Affine::scale_about(2.0, (40.0, 40.0));
    transform_layer(
        &mut doc,
        id,
        map,
        Quality::Automatic,
        &mut FontLibrary::new(Vec::new()),
    );
    assert!(spec(&doc, id).is_transformed());
    let size = doc.source_of(id).unwrap().area();
    doc.edit_smart(id, |s| s.reset(size));
    assert_eq!(
        doc.layer(id).unwrap().pixel_bounds(),
        IRect::new(20, 20, 40, 40)
    );
}

#[test]
fn a_selection_becomes_the_mask_of_the_filters() {
    let (mut doc, id) = square();
    let mut chosen = Plane::<u8>::new(0);
    chosen.write_rect(IRect::new(0, 0, 100, 40), &[255; 4000]);
    doc.selection = Some(chosen);
    assert!(doc.add_smart_filter(id, Adjustment::Invert));
    assert!(doc.selection.is_none());
    assert_eq!(at(&doc, 25, 30), [0, 255, 255, 255], "inverted");
    assert_eq!(at(&doc, 25, 50), [255, 0, 0, 255], "left alone");
    // A second one shares the mask.
    doc.add_smart_filter(id, Filter::GaussianBlur { radius: 1.0 });
    assert_eq!(at(&doc, 25, 50), [255, 0, 0, 255]);
    // The whole list can be switched off, and the mask as well.
    doc.edit_smart(id, |s| s.filters_off = true);
    assert_eq!(at(&doc, 25, 30), [255, 0, 0, 255]);
    doc.edit_smart(id, |s| (s.filters_off, s.filter_mask.off) = (false, true));
    assert_eq!(at(&doc, 25, 50), [0, 255, 255, 255]);
    // The mask goes with the last filter.
    doc.edit_smart_filters(id, Vec::clear);
    assert!(doc.layer(id).unwrap().filter_mask().is_none());
}

#[test]
fn painting_on_the_mask_of_the_filters_shows_and_undoes() {
    let (mut doc, id) = square();
    doc.add_smart_filter(id, Adjustment::Invert);
    doc.edit_smart(id, |s| s.filter_mask.plane = Some(Plane::new(255)));
    doc.edit_filter_mask(Some(id));
    let mut history = History::with_limit(50);
    let before = doc.clone();
    let area = IRect::new(20, 20, 10, 10);
    assert!({
        let mut chosen = Plane::new(0);
        chosen.write_rect(area, &[255; 100]);
        doc.selection = Some(chosen);
        let done = photogon_core::paint::mask::fill_mask(&mut doc, id, 0, 1.0);
        doc.selection = None;
        done
    });
    history.commit("Brush", &before, &doc);
    assert_eq!(at(&doc, 25, 25), [255, 0, 0, 255], "hidden there");
    assert_eq!(at(&doc, 25, 35), [0, 255, 255, 255]);
    assert!(
        doc.layer(id).unwrap().mask.is_none(),
        "not the layer's own mask"
    );
    history.undo(&mut doc);
    assert_eq!(at(&doc, 25, 25), [0, 255, 255, 255]);
}

#[test]
fn bends_masks_and_adjustments_are_saved() {
    let (mut doc, id) = square();
    doc.add_smart_filter(id, Adjustment::Posterize { levels: 3 });
    doc.add_smart_filter(id, Filter::GaussianBlur { radius: 2.0 });
    bend(
        &mut doc,
        id,
        [(20.0, 20.0), (60.0, 30.0), (60.0, 60.0), (20.0, 60.0)],
    );
    let mut mask = Plane::new(255);
    mask.write_rect(IRect::new(20, 20, 5, 5), &[0; 25]);
    doc.edit_smart(id, |s| s.filter_mask.plane = Some(mask));
    let back = project::from_bytes(&project::to_bytes(&doc).unwrap())
        .unwrap()
        .doc;
    let (a, b) = (spec(&doc, id), spec(&back, id));
    assert_eq!(a.filters, b.filters);
    let size = doc.source_of(id).unwrap().area();
    let end = |s: &SmartSpec| s.bend.as_ref().map(|b| b.frame(size).map(|v| v.round()));
    assert_eq!(end(a), end(b));
    assert!(matches!(b.filters[0].work, SmartWork::Adjust(_)));
    let hidden = back
        .layer(id)
        .unwrap()
        .filter_mask()
        .map(|m| (m.get(22, 22), m.get(40, 40)));
    assert_eq!(hidden, Some((0, 255)));
}

#[test]
fn convert_to_layers_puts_them_where_the_object_was() {
    let mut doc = Document::empty(100, 100);
    for (name, x) in [("Left", 10), ("Right", 60)] {
        let mut layer = Layer::raster(doc.allocate_id(), name);
        for y in 10..20 {
            for dx in 0..10 {
                layer.pixels.set8(x + dx, y, [200, 0, 0, 255]);
            }
        }
        doc.insert_top(layer);
    }
    let all = doc.root().to_vec();
    let id = doc.convert_all_to_smart(&all).unwrap();
    let mut fonts = FontLibrary::new(Vec::new());
    let twice = kurbo::Affine::scale_about(0.5, (10.0, 10.0));
    transform_layer(&mut doc, id, twice, Quality::Automatic, &mut fonts);
    if let Some(l) = doc.layer_mut(id) {
        l.props.opacity = 0.5;
        l.props.offset = (0, 40);
    }
    let (group, lost) = doc.smart_to_layers(id, &mut fonts).unwrap();
    assert!(!lost && doc.layer(id).is_none());
    let layer = doc.layer(group).unwrap();
    assert!(layer.is_group() && layer.props.opacity == 0.5);
    let names: Vec<_> = doc.subtree(group)[1..]
        .iter()
        .map(|&i| {
            (
                doc.layer(i).unwrap().props.name.clone(),
                doc.layer(i).unwrap().pixel_bounds(),
            )
        })
        .collect();
    let left = ("Left".to_owned(), IRect::new(10, 50, 5, 5));
    let right = ("Right".to_owned(), IRect::new(35, 50, 5, 5));
    assert_eq!(names, [left, right]);
}

#[test]
fn a_single_layer_comes_back_as_itself_with_its_filters() {
    let (mut doc, id) = square();
    doc.add_smart_filter(id, Adjustment::Invert);
    let (only, lost) = doc
        .smart_to_layers(id, &mut FontLibrary::new(Vec::new()))
        .unwrap();
    assert!(!lost);
    let layer = doc.layer(only).unwrap();
    assert!(matches!(layer.props.kind, LayerKind::Raster));
    assert_eq!(layer.props.name, "Square");
    assert_eq!(at(&doc, 25, 30), [0, 255, 255, 255]);
}
