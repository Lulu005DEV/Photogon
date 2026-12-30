//! Everything the editor can put in a document survives a project round trip.

#![allow(clippy::unwrap_used)]

use photogon_core::adjust::Adjustment;
use photogon_core::composite::flatten;
use photogon_core::doc::{DropShadow, MaskStart, ShapeKind, ShapeSpec, TextSpec, add_mask};
use photogon_core::io::project;
use photogon_core::select::{self, SelectOp};
use photogon_core::{Document, IRect, Layer, LayerKind};

fn rich_document() -> Document {
    let mut doc = Document::new(400, 300, Some([30, 60, 90, 255]));
    let shape = ShapeSpec {
        kind: ShapeKind::Ellipse,
        width: 80.0,
        height: 60.0,
        fill: Some([250, 200, 20, 255]),
        stroke: None,
        transform: [1.0, 0.0, 0.0, 1.0, 40.0, 40.0],
        paint: None,
        stroke_paint: None,
    };
    let mut layer = Layer::new(
        doc.allocate_id(),
        "Shape",
        LayerKind::Shape(Box::new(shape)),
    );
    layer.props.effects.drop_shadow = vec![DropShadow::default()];
    let shape_id = doc.insert_top(layer);
    add_mask(&mut doc, shape_id, MaskStart::HideAll);
    let mut text = TextSpec {
        text: "Photogon rich\ntext".into(),
        bold: true,
        box_width: Some(240.0),
        ..TextSpec::default()
    };
    let red = photogon_core::doc::CharStyle {
        color: Some([255, 0, 0, 255]),
        underline: Some(true),
        ..Default::default()
    };
    text.style_range(0..4, &red);
    text.set_para(1, |p| p.indent_first = 14.0);
    let mut layer = Layer::new(doc.allocate_id(), "Text", LayerKind::Text(Box::new(text)));
    layer.props.clipped = true;
    doc.insert_top(layer);
    let adjustment = Adjustment::HueSaturation {
        hue: 40,
        saturation: -10,
        lightness: 0,
        colorize: false,
        ranges: None,
        limits: None,
    };
    let kind = LayerKind::Adjustment(Box::new(adjustment));
    let layer = Layer::new(doc.allocate_id(), "Hue", kind);
    doc.insert_top(layer);
    let area = select::rectangle(IRect::new(10, 20, 100, 50), doc.canvas());
    select::apply(&mut doc, area, SelectOp::Replace, 4.0);
    doc
}

#[test]
fn settings_masks_and_selection_survive() {
    let doc = rich_document();
    let bytes = project::to_bytes(&doc).unwrap();
    let back = project::from_bytes(&bytes).unwrap();
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    let back = back.doc;
    for (a, b) in doc.rows().iter().zip(back.rows()) {
        let (a, b) = (doc.layer(a.id).unwrap(), back.layer(b.id).unwrap());
        assert_eq!(a.props, b.props, "{}", a.props.name);
        assert_eq!(a.mask.is_some(), b.mask.is_some(), "{}", a.props.name);
    }
    assert_eq!(flatten(&doc), flatten(&back));
    assert_eq!(select::bounds(&doc), select::bounds(&back));
    let selected = |d: &Document| {
        let plane = d.selection.as_ref().unwrap();
        (0..300)
            .flat_map(|y| (0..400).map(move |x| (x, y)))
            .map(|(x, y)| plane.get(x, y))
            .collect::<Vec<u8>>()
    };
    assert_eq!(selected(&doc), selected(&back));
}
