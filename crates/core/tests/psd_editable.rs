//! What stays editable in a PSD, and what is said when something is not.

#![allow(clippy::unwrap_used)]

use photogon_core::depth::Depth;
use photogon_core::doc::{
    Anchor, Bend, ChannelKind, CombineOp, PenPath, ShapeKind, ShapeSpec, SmartSpec, StrokeStyle,
    SubPath, VectorMask,
};
use photogon_core::fill::{Fill, Pattern, PatternFill, PatternRef};
use photogon_core::filter::Filter;
use photogon_core::io::psd::{from_bytes, to_bytes, to_bytes_as};
use photogon_core::mode::ColorMode;
use photogon_core::transform::Lattice;
use photogon_core::vector::combine::{as_part, join};
use photogon_core::vector::render_shape;
use photogon_core::{Document, IRect, Layer, LayerId, LayerKind, Pixels, Plane};

fn doc() -> Document {
    Document::new(120, 90, Some([255; 4]))
}

fn patch(doc: &mut Document, name: &str) -> LayerId {
    let mut layer = Layer::raster(doc.allocate_id(), name);
    let rect = IRect::new(20, 10, 60, 40);
    let px: Vec<_> = (0..rect.area())
        .map(|i| [(i % 60 * 4) as u8, (i / 60 * 6) as u8, 90, 255])
        .collect();
    layer.write_canvas8(rect, &px);
    let id = doc.insert_top(layer);
    doc.active = Some(id);
    id
}

fn again(doc: &Document) -> Document {
    let (bytes, warnings) = to_bytes(doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    from_bytes(&bytes).unwrap().doc
}

fn named<'a>(doc: &'a Document, name: &str) -> &'a Layer {
    doc.layers().find(|l| l.props.name == name).unwrap()
}

fn round(cx: f32, cy: f32) -> SubPath {
    let point = |x: f32, y: f32| Anchor::corner([cx + x, cy + y]);
    SubPath {
        anchors: vec![point(-20.0, -20.0), point(20.0, -20.0), point(0.0, 20.0)],
        closed: true,
        ..SubPath::default()
    }
}

#[test]
fn sixteen_and_thirty_two_bits_and_gray_stay() {
    for (depth, gray) in [
        (Depth::Sixteen, false),
        (Depth::Float, false),
        (Depth::Eight, true),
        (Depth::Sixteen, true),
    ] {
        let mut d = doc();
        let id = patch(&mut d, "Ramp");
        d.set_depth(depth);
        if gray {
            d.info.mode = ColorMode::Gray;
        }
        // A value that 8 bits have no place for.
        let fine = 0.300_1;
        let px = [fine, fine, fine, 1.0];
        d.layer_mut(id).unwrap().pixels.set(30, 20, px);
        for wide in [false, true] {
            let (bytes, warnings) = to_bytes_as(&d, wide).unwrap();
            assert!(warnings.is_empty(), "{warnings:?}");
            let back = from_bytes(&bytes).unwrap().doc;
            assert_eq!((back.depth, &back.info.mode), (d.depth, &d.info.mode));
            let layer = named(&back, "Ramp");
            let (ox, oy) = layer.props.offset;
            let got = layer.pixels.get(30 - ox, 20 - oy)[0];
            let close = if depth == Depth::Eight { 3e-3 } else { 2e-5 };
            assert!((got - fine).abs() < close, "{depth:?} {gray}: {got}");
        }
    }
}

#[test]
fn shapes_stay_shapes() {
    let whole = ShapeSpec {
        kind: ShapeKind::RoundedRect {
            radii: [4.0, 8.0, 0.0, 12.0],
        },
        width: 50.0,
        height: 30.0,
        fill: Some([10, 120, 200, 255]),
        stroke: Some(StrokeStyle::solid([255, 0, 0, 255], 3.0)),
        transform: [1.0, 0.0, 0.0, 1.0, 20.0, 15.0],
        ..ShapeSpec::default()
    };
    let hole = ShapeSpec {
        kind: ShapeKind::Ellipse,
        width: 10.0,
        height: 10.0,
        transform: [1.0, 0.0, 0.0, 1.0, 40.0, 25.0],
        ..ShapeSpec::default()
    };
    let hole = as_part(&hole, (0, 0), CombineOp::Subtract);
    for spec in [whole.clone(), join(&whole, (0, 0), hole)] {
        let mut d = doc();
        let ink = render_shape(&spec);
        let kind = LayerKind::Shape(Box::new(spec.clone()));
        let mut layer = Layer::new(d.allocate_id(), "Box", kind);
        layer.pixels = Pixels::from_u8(ink.clone(), d.depth);
        d.insert_top(layer);
        let back = again(&d);
        let LayerKind::Shape(s) = &named(&back, "Box").props.kind else {
            panic!("not a shape");
        };
        assert_eq!((&s.fill, &s.stroke), (&spec.fill, &spec.stroke));
        // Drawn again from its settings it is the same picture.
        let now = render_shape(s);
        for (x, y) in [(20, 15), (22, 17), (45, 30), (69, 44), (40, 25)] {
            let (a, b) = (ink.get(x, y), now.get(x, y));
            assert!(
                (0..4).all(|k| a[k].abs_diff(b[k]) < 3),
                "{x} {y} {a:?} {b:?}"
            );
        }
    }
}

#[test]
fn a_pattern_fill_brings_its_pattern() {
    let mut d = doc();
    let tile: Vec<_> = (0..64u8).map(|i| [i * 3, 9, 200, 255]).collect();
    let id = 4;
    d.extras
        .patterns
        .push(Pattern::new(id, "Squares", 8, 8, tile).unwrap());
    let fill = Fill::Pattern(PatternFill {
        pattern: PatternRef::Doc(id),
        scale: 150.0,
        ..PatternFill::default()
    });
    let layer = Layer::new(d.allocate_id(), "Tiles", LayerKind::Fill(Box::new(fill)));
    d.insert_top(layer);
    let back = again(&d);
    let LayerKind::Fill(fill) = &named(&back, "Tiles").props.kind else {
        panic!("not a fill");
    };
    let Fill::Pattern(p) = &**fill else {
        panic!("not a pattern");
    };
    assert_eq!(p.scale, 150.0);
    let own = &back.extras.patterns[0];
    assert_eq!((own.name.as_str(), own.w, own.h), ("Squares", 8, 8));
    assert_eq!(own.pixels, d.extras.patterns[0].pixels);
}

fn smart(d: &Document) -> &SmartSpec {
    match &named(d, "Smart").props.kind {
        LayerKind::Smart(s) => s,
        other => panic!("not a smart object: {other:?}"),
    }
}

#[test]
fn smart_objects_keep_their_file_warp_and_filters() {
    let mut d = doc();
    let id = patch(&mut d, "Smart");
    assert!(d.convert_to_smart(id));
    let blur = Filter::GaussianBlur { radius: 2.5 };
    assert!(d.add_smart_filter(id, blur));
    let thirds = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
    let points = (0..16)
        .map(|i| {
            let bulge = if matches!(i, 5 | 6 | 9 | 10) {
                6.0
            } else {
                0.0
            };
            [thirds[i % 4] * 60.0 + bulge, thirds[i / 4] * 40.0]
        })
        .collect();
    if let LayerKind::Smart(s) = &mut d.layer_mut(id).unwrap().props.kind {
        s.bend = Some(Bend::Surface(Lattice {
            across: vec![0.0, 1.0],
            down: vec![0.0, 1.0],
            points,
        }));
    }
    d.refresh_smart(id);
    let back = again(&d);
    let (a, b) = (smart(&d), smart(&back));
    assert_eq!(a.filters[0].work, b.filters[0].work);
    let Some(Bend::Surface(l)) = &b.bend else {
        panic!("the warp is gone: {:?}", b.bend);
    };
    assert!((l.points[5][0] - 26.0).abs() < 1e-6);
    let source = back.source(b.source).unwrap();
    assert_eq!((source.w, source.h), (60, 40));
}

#[test]
fn paths_channels_comps_and_the_vector_mask_stay() {
    let mut d = doc();
    let id = patch(&mut d, "Cut");
    let mut hole = round(60.0, 40.0);
    hole.op = Some(CombineOp::Subtract);
    let path = PenPath {
        subpaths: vec![round(50.0, 35.0), hole],
        ..PenPath::default()
    };
    let layer = d.layer_mut(id).unwrap();
    layer.props.vector_mask = Some(Box::new(VectorMask {
        density: 0.6,
        feather: 2.0,
        ..VectorMask::default()
    }));
    layer.set_vector_mask_path(path.clone());
    d.paths.push(PenPath {
        name: "Ümriss".into(),
        ..path.clone()
    });
    d.paths.push(PenPath { work: true, ..path });
    let mut plane = Plane::default();
    plane.set(7, 8, 200u8);
    d.add_channel(Some("Knife".into()), ChannelKind::Alpha, plane);
    d.add_comp("First", [true, true, false]);
    let back = again(&d);
    let mask = named(&back, "Cut").props.vector_mask.as_ref().unwrap();
    assert!((mask.density - 0.6).abs() < 3e-3 && mask.feather == 2.0);
    assert_eq!(mask.path.subpaths[1].op, Some(CombineOp::Subtract));
    let names: Vec<_> = back
        .paths
        .iter()
        .map(|p| (p.name.as_str(), p.work))
        .collect();
    assert!(names.contains(&("Ümriss", false)), "{names:?}");
    assert!(back.paths.iter().any(|p| p.work));
    let knife = &back.channels()[0];
    assert_eq!((knife.name.as_str(), knife.plane.get(7, 8)), ("Knife", 200));
    assert_eq!(back.extras.comps[0].name, "First");
}
