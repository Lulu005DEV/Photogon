//! Defringe, removing mattes, and vector masks on layers (0.3 Phase 5).

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::composite::render_display;
use photogon_core::doc::{Anchor, PenPath, SubPath};
use photogon_core::io::project;
use photogon_core::text::FontLibrary;
use photogon_core::transform::{Quality, transform_layer};
use photogon_core::{Document, IRect, Layer, LayerId};

const SIZE: (u32, u32) = (700, 500);

/// A green block with a blue rim `rim` pixels wide and, outside that, one
/// more half-transparent blue pixel.
fn block(rim: i32) -> (Document, LayerId) {
    let mut doc = Document::new(SIZE.0, SIZE.1, None);
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    let area = IRect::new(200, 200, 200, 100);
    layer.write_canvas8(area, &vec![[0, 0, 255, 128]; area.area()]);
    let solid = IRect::new(201, 201, 198, 98);
    layer.write_canvas8(solid, &vec![[0, 0, 255, 255]; solid.area()]);
    let inner = IRect::new(201 + rim, 201 + rim, 198 - 2 * rim, 98 - 2 * rim);
    layer.write_canvas8(inner, &vec![[0, 200, 0, 255]; inner.area()]);
    (doc, id)
}

#[test]
fn defringe_gives_the_edge_the_colour_inside_it() {
    let (mut doc, id) = block(2);
    assert!(doc.defringe(id, 2));
    let layer = doc.layer(id).unwrap();
    assert_eq!(layer.pixel8(200, 250), [0, 200, 0, 128], "coverage stays");
    assert_eq!(layer.pixel8(201, 250), [0, 200, 0, 255]);
    assert_eq!(layer.pixel8(201, 201), [0, 200, 0, 255], "the corner too");
    assert_eq!(layer.pixel8(199, 250)[3], 0);
    // A width that does not reach the inside leaves blue in the edge.
    let (mut doc, id) = block(4);
    assert!(doc.defringe(id, 1));
    assert_eq!(doc.layer(id).unwrap().pixel8(200, 250), [0, 0, 255, 128]);
}

#[test]
fn removing_a_matte_gives_back_the_colour_that_was_mixed() {
    // Pure red at half coverage, mixed with black and with white.
    for (matte, mixed) in [
        ([0, 0, 0, 255], [128, 0, 0, 128]),
        (WHITE, [255, 127, 127, 128]),
    ] {
        let mut doc = Document::new(SIZE.0, SIZE.1, None);
        let id = doc.active.unwrap();
        let area = IRect::new(250, 250, 20, 20);
        doc.layer_mut(id)
            .unwrap()
            .write_canvas8(area, &vec![mixed; area.area()]);
        assert!(doc.remove_matte(id, matte));
        let p = doc.layer(id).unwrap().pixel8(260, 260);
        assert!(
            p[0] >= 254 && p[1] <= 1 && p[2] <= 1 && p[3] == 128,
            "{p:?}"
        );
    }
}

fn oblong(x: f32, y: f32, w: f32, h: f32) -> PenPath {
    let corner = |x, y| Anchor::corner([x, y]);
    PenPath {
        name: "Path".into(),
        subpaths: vec![SubPath {
            anchors: vec![
                corner(x, y),
                corner(x + w, y),
                corner(x + w, y + h),
                corner(x, y + h),
            ],
            closed: true,
            op: None,
        }],
        ..PenPath::default()
    }
}

/// A red layer over the whole canvas with a vector mask across tile edges.
fn masked() -> (Document, LayerId) {
    let mut doc = Document::new(SIZE.0, SIZE.1, Some(WHITE));
    let mut layer = Layer::raster(doc.allocate_id(), "Red");
    let canvas = doc.canvas();
    layer.write_canvas8(canvas, &vec![[255, 0, 0, 255]; canvas.area()]);
    let id = doc.insert_top(layer);
    assert!(doc.add_vector_mask(id, false, Some(&oblong(200.0, 200.0, 200.0, 100.0))));
    assert!(!doc.add_vector_mask(id, true, None), "one is enough");
    (doc, id)
}

fn red(doc: &Document, x: i32, y: i32) -> bool {
    render_display(doc, IRect::new(x, y, 1, 1))[0] == [255, 0, 0, 255]
}

#[test]
fn a_vector_mask_hides_what_is_outside_and_moves_with_the_layer() {
    let (mut doc, id) = masked();
    assert!(red(&doc, 210, 210) && red(&doc, 390, 290));
    assert!(!red(&doc, 190, 250) && !red(&doc, 410, 250));
    doc.translate_layer(id, 100, 0);
    assert!(red(&doc, 490, 250) && !red(&doc, 250, 250));
    let path = doc.layer(id).unwrap().vector_mask_path().unwrap();
    assert_eq!(path.subpaths[0].anchors[0].point, [300.0, 200.0]);
    let mut fonts = FontLibrary::new(Vec::new());
    let half = kurbo::Affine::scale(0.5);
    transform_layer(&mut doc, id, half, Quality::Final, &mut fonts);
    assert!(red(&doc, 160, 110) && !red(&doc, 260, 110));
}

#[test]
fn a_vector_mask_is_saved_in_projects_and_psd_files_and_can_be_baked() {
    let (mut doc, id) = masked();
    let again = project::from_bytes(&project::to_bytes(&doc).unwrap())
        .unwrap()
        .doc;
    assert_eq!(again.layer(id).unwrap().props, doc.layer(id).unwrap().props);
    let (bytes, _) = photogon_core::io::psd::to_bytes(&doc).unwrap();
    let psd = photogon_core::io::psd::from_bytes(&bytes).unwrap().doc;
    let layer = psd.layers().find(|l| l.props.name == "Red").unwrap();
    let points = &layer.vector_mask_path().unwrap().subpaths[0].anchors;
    assert!((points[2].point[0] - 400.0).abs() < 0.01);
    assert!(red(&psd, 210, 210) && !red(&psd, 190, 250));
    assert!(doc.layer_mut(id).unwrap().bake_vector_mask());
    assert!(doc.layer(id).unwrap().mask.is_some());
    assert!(red(&doc, 210, 210) && !red(&doc, 190, 250));
}

#[test]
fn hide_all_hides_until_there_is_a_path_and_off_shows_everything() {
    let (mut doc, id) = masked();
    let layer = doc.layer_mut(id).unwrap();
    layer.set_vector_mask_path(PenPath::default());
    assert!(red(&doc, 10, 10), "no path yet: Reveal All");
    let mask = doc.layer_mut(id).unwrap().props.vector_mask.as_mut();
    mask.unwrap().hide = true;
    assert!(!red(&doc, 250, 250));
    let mask = doc.layer_mut(id).unwrap().props.vector_mask.as_mut();
    mask.unwrap().disabled = true;
    assert!(red(&doc, 250, 250));
}
