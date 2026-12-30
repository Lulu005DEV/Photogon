//! Ways of putting layers together that were measured from files made with
//! Photoshop (the tests of psd-tools and ag-psd, both MIT).

#![allow(clippy::unwrap_used)]

mod support_styles;

use photogon_core::adjust::Adjustment;
use photogon_core::blend::BlendMode;
use photogon_core::doc::*;
use photogon_core::mode::ModeRequest;
use photogon_core::{Document, IRect, Layer};
use support_styles::*;

fn line(color: [u8; 4], size: f32, blend: BlendMode) -> Outline {
    Outline {
        color,
        size,
        blend,
        position: StrokePosition::Outside,
        ..Outline::default()
    }
}

#[test]
fn the_upper_of_two_strokes_blends_with_what_is_below_the_layer() {
    let (upper, lower) = ([250, 231, 101, 255], [131, 189, 234, 255]);
    let doc = styled(LayerEffects {
        stroke: vec![
            line(upper, 4.0, BlendMode::Multiply),
            line(lower, 12.0, BlendMode::Normal),
        ],
        ..LayerEffects::default()
    });
    // On white it keeps its color, though the lower stroke lies there too.
    assert_eq!(at(&doc, 33, 50), upper);
    assert_eq!(at(&doc, 27, 50), lower);
}

fn filled(doc: &mut Document, rect: IRect, color: [u8; 4], clipped: bool) -> Layer {
    let mut layer = Layer::raster(doc.allocate_id(), "Fill");
    layer.write_canvas8(rect, &vec![color; rect.area()]);
    layer.props.clipped = clipped;
    layer
}

#[test]
fn a_layer_clipped_to_a_shape_stays_under_its_line() {
    let mut doc = Document::new(60, 60, Some(WHITE));
    let spec = ShapeSpec {
        width: 40.0,
        height: 40.0,
        fill: Some(RED),
        stroke: Some(StrokeStyle {
            color: [0, 0, 255, 255],
            width: 6.0,
            align: StrokeAlign::Inside,
            ..StrokeStyle::solid([0; 4], 0.0)
        }),
        transform: [1.0, 0.0, 0.0, 1.0, 10.0, 10.0],
        ..ShapeSpec::default()
    };
    let id = doc.allocate_id();
    let mut shape = Layer::raster(id, "Shape");
    shape.props.kind = LayerKind::Shape(Box::new(spec));
    doc.insert_top(shape);
    doc.redraw_shape(id);
    let over = filled(&mut doc, IRect::new(0, 0, 30, 60), GREEN, true);
    doc.insert_top(over);
    assert_eq!(at(&doc, 12, 30), [0, 0, 255, 255], "the line");
    assert_eq!(at(&doc, 20, 30), GREEN, "the clipped layer inside");
    assert_eq!(at(&doc, 40, 30), RED, "the shape beside it");
    assert_eq!(at(&doc, 5, 30), WHITE, "nothing outside");
}

#[test]
fn a_layer_clipped_to_an_adjustment_stays_on_what_that_changes() {
    let mut doc = Document::new(60, 60, None);
    let below = filled(&mut doc, IRect::new(10, 10, 20, 20), RED, false);
    doc.insert_top(below);
    let mut invert = Layer::raster(doc.allocate_id(), "Invert");
    invert.props.kind = LayerKind::Adjustment(Box::new(Adjustment::Invert));
    doc.insert_top(invert);
    let over = filled(&mut doc, IRect::new(20, 0, 40, 60), GREEN, true);
    doc.insert_top(over);
    assert_eq!(at(&doc, 15, 20), [35, 215, 225, 255]);
    assert_eq!(at(&doc, 25, 20), GREEN);
    assert_eq!(at(&doc, 45, 20)[3], 0, "nothing where there was nothing");
}

#[test]
fn a_soft_edged_knockout_is_mixed_in_once() {
    let mut doc = Document::new(20, 20, Some([200, 200, 200, 255]));
    let bottom = doc.root()[0];
    doc.layer_mut(bottom).unwrap().props.background = true;
    let middle = filled(&mut doc, IRect::new(0, 0, 20, 20), [90, 90, 90, 255], false);
    doc.insert_top(middle);
    let mut top = filled(&mut doc, IRect::new(0, 0, 20, 20), [0, 0, 0, 128], false);
    top.props.blend = BlendMode::LinearBurn;
    top.props.advanced.fill = 0.5;
    top.props.advanced.knockout = Knockout::Deep;
    doc.insert_top(top);
    // Half of black burns the Background to 200 - 127.5; half of that and
    // half of the layer between.
    let got = at(&doc, 5, 5)[0];
    assert!((80..=82).contains(&got), "{got}");
}

#[test]
fn exposure_in_grayscale_goes_by_the_profile() {
    let mut doc = Document::new(8, 8, Some([79, 79, 79, 255]));
    doc.convert_mode(&ModeRequest::Gray).unwrap();
    let curve = photogon_core::cms::Tone::Gain(20).profile();
    doc.info.icc = Some(curve.bytes().clone());
    let before = at(&doc, 2, 2)[0];
    let mut exposure = Layer::raster(doc.allocate_id(), "Exposure");
    exposure.props.kind = LayerKind::Adjustment(Box::new(Adjustment::Exposure {
        stops: 1.0,
        offset: 0.0,
        gamma: 1.0,
    }));
    doc.insert_top(exposure);
    let own = photogon_core::cms::gray_curve(doc.info.icc.as_ref());
    let want = own.number(own.light(f32::from(before) / 255.0) * 2.0) * 255.0;
    let got = f32::from(at(&doc, 2, 2)[0]);
    assert!(
        (got - want).abs() <= 1.0,
        "{before} gives {got}, not {want}"
    );
}
