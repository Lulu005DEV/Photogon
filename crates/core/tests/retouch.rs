//! Clone stamp, healing brush and pen paths.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::composite::{flatten, render_display as render};
use photogon_core::doc::{Anchor, PenPath, ShapeSpec, StrokeStyle, SubPath};
use photogon_core::history::History;
use photogon_core::paint::{BrushSettings, CloneSource, Stroke, StrokeMode, heal};
use photogon_core::select::SelectOp;
use photogon_core::tile::Plane;
use photogon_core::vector::pen;
use photogon_core::{Document, IRect, LayerKind};

const RED: [u8; 4] = [255, 0, 0, 255];

fn at(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    render(doc, IRect::new(x, y, 1, 1))[0]
}

fn square(doc: &mut Document, rect: IRect, color: [u8; 4]) {
    let layer = doc.active_layer_mut().unwrap();
    layer.write_canvas8(rect, &vec![color; rect.area()]);
}

fn triangle() -> PenPath {
    let anchors = [[20.0, 20.0], [180.0, 20.0], [20.0, 180.0]].map(Anchor::corner);
    PenPath {
        name: "Path 1".into(),
        subpaths: vec![SubPath {
            anchors: anchors.to_vec(),
            closed: true,
            op: None,
        }],
        ..PenPath::default()
    }
}

#[test]
fn clone_copies_from_the_offset() {
    let mut doc = Document::new(200, 200, Some(WHITE));
    square(&mut doc, IRect::new(20, 20, 40, 40), RED);
    let id = doc.active.unwrap();
    // Painting 100 px to the right of the red square.
    let source = CloneSource::layer(&doc, id, (-100, 0)).unwrap();
    let mode = StrokeMode::Clone(Box::new(source));
    let brush = BrushSettings {
        size: 16.0,
        hardness: 1.0,
        ..BrushSettings::default()
    };
    Stroke::begin(&mut doc, id, mode, brush, (140.0, 40.0)).unwrap();
    assert_eq!(at(&doc, 140, 40), RED);
    assert_eq!(at(&doc, 140, 100), WHITE);
}

#[test]
fn healing_matches_the_surrounding_tone() {
    // A grey-to-grey picture: the blemish is black, the source is darker grey.
    let mut doc = Document::new(200, 200, Some([200, 200, 200, 255]));
    square(&mut doc, IRect::new(100, 0, 100, 200), [90, 90, 90, 255]);
    square(&mut doc, IRect::new(40, 90, 10, 10), [0, 0, 0, 255]);
    let id = doc.active.unwrap();
    let source = CloneSource::layer(&doc, id, (100, 0)).unwrap();
    let mut coverage = Plane::new(0);
    let spot = IRect::new(35, 85, 20, 20);
    coverage.write_rect(spot, &vec![255u8; spot.area()]);
    assert!(heal(&mut doc, id, &coverage, &source, 1.0));
    let healed = at(&doc, 45, 95);
    assert!(healed[0].abs_diff(200) <= 2, "{healed:?}");
    assert_eq!(healed[3], 255);
}

#[test]
fn paths_select_fill_stroke_and_become_shapes() {
    let mut doc = Document::new(200, 200, Some(WHITE));
    let id = doc.active.unwrap();
    let path = triangle();
    assert!(pen::to_selection(&mut doc, &path, SelectOp::Replace, 0.0));
    assert_eq!(doc.selection.as_ref().unwrap().get(40, 40), 255);
    assert_eq!(doc.selection.as_ref().unwrap().get(170, 170), 0);
    doc.selection = None;
    assert!(pen::fill(&mut doc, id, &path, RED, 1.0));
    assert_eq!(at(&doc, 40, 40), RED);
    assert_eq!(at(&doc, 170, 170), WHITE);
    let line = StrokeStyle::solid([0, 0, 255, 255], 6.0);
    assert!(pen::stroke(&mut doc, id, &path, line, 1.0));
    assert_eq!(at(&doc, 100, 20), [0, 0, 255, 255]);
    let green = ShapeSpec {
        fill: Some([0, 255, 0, 255]),
        ..ShapeSpec::default()
    };
    let shape = pen::to_shape_layer_as(&mut doc, &path, green).unwrap();
    assert!(matches!(
        doc.layer(shape).unwrap().props.kind,
        LayerKind::Shape(_)
    ));
    assert_eq!(at(&doc, 40, 40), [0, 255, 0, 255]);
}

#[test]
fn paths_are_undoable_saved_and_cropped() {
    let mut doc = Document::new(200, 200, Some(WHITE));
    let mut history = History::default();
    let before = doc.clone();
    doc.paths.push(triangle());
    assert!(history.commit("Pen", &before, &doc));
    assert!(history.undo(&mut doc));
    assert!(doc.paths.is_empty());
    assert!(history.redo(&mut doc));

    let bytes = photogon_core::io::project::to_bytes(&doc).unwrap();
    let back = photogon_core::io::project::from_bytes(&bytes).unwrap();
    assert_eq!(back.doc.paths, doc.paths);
    assert_eq!(flatten(&back.doc), flatten(&doc));

    let crop = IRect::new(10, 10, 100, 100);
    assert!(photogon_core::transform::crop(&mut doc, crop, false));
    assert_eq!(doc.paths[0].subpaths[0].anchors[0].point, [10.0, 10.0]);
}
