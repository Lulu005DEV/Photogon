//! Fill opacity, Blend If, knockout and channel blending, checked at known
//! pixel values.

#![allow(clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::composite::render_display as render;
use photogon_core::doc::{BlendRange, DropShadow, Knockout};
use photogon_core::{Document, IRect, Layer, LayerId, LayerKind};

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const WHITE: [u8; 4] = [255; 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];

fn canvas() -> Document {
    Document::empty(40, 40)
}

fn solid(doc: &mut Document, rect: IRect, color: [u8; 4]) -> LayerId {
    let mut layer = Layer::raster(doc.allocate_id(), "Layer");
    layer.write_canvas8(rect, &vec![color; rect.area()]);
    doc.insert_top(layer)
}

fn full() -> IRect {
    IRect::new(0, 0, 40, 40)
}

fn at(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    render(doc, IRect::new(x, y, 1, 1))[0]
}

fn near(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 1)
}

fn props(doc: &mut Document, id: LayerId) -> &mut photogon_core::doc::LayerProps {
    &mut doc.layer_mut(id).unwrap().props
}

#[test]
fn fill_opacity_fades_pixels_but_not_the_shadow() {
    let mut d = canvas();
    solid(&mut d, full(), WHITE);
    let top = solid(&mut d, IRect::new(10, 10, 20, 20), RED);
    props(&mut d, top).advanced.fill = 0.5;
    assert!(near(at(&d, 20, 20), [255, 128, 128, 255]));
    // The layer's opacity still fades the whole layer, effects included.
    props(&mut d, top).opacity = 0.5;
    assert!(near(at(&d, 20, 20), [255, 191, 191, 255]));
    props(&mut d, top).opacity = 1.0;
    props(&mut d, top).advanced.fill = 0.0;
    assert_eq!(at(&d, 20, 20), WHITE);
    // A shadow reaches under a layer with no fill, and shows if the layer is
    // not to knock it out.
    props(&mut d, top).effects.drop_shadow = vec![DropShadow {
        color: BLACK,
        opacity: 1.0,
        angle: 0.0,
        global_light: false,
        distance: 5.0,
        size: 0.0,
        blend: BlendMode::Normal,
        knocked_out: false,
        ..DropShadow::default()
    }];
    assert_eq!(at(&d, 20, 20), BLACK);
    props(&mut d, top).effects.drop_shadow[0].knocked_out = true;
    assert_eq!(at(&d, 20, 20), WHITE);
    props(&mut d, top).advanced.fill = 1.0;
    assert_eq!(at(&d, 20, 20), RED);
}

#[test]
fn blend_if_underlying_shows_the_layer_only_over_dark_pixels() {
    let mut d = canvas();
    solid(&mut d, IRect::new(0, 0, 20, 40), BLACK);
    solid(&mut d, IRect::new(20, 0, 20, 40), WHITE);
    let top = solid(&mut d, full(), RED);
    props(&mut d, top).advanced.blend_if.under[0] = BlendRange {
        lo: 0,
        lo_soft: 0,
        hi_soft: 100,
        hi: 100,
    };
    assert_eq!(at(&d, 5, 5), RED);
    assert_eq!(at(&d, 30, 5), WHITE);
}

#[test]
fn blend_if_this_layer_fades_with_a_split_slider() {
    let mut d = canvas();
    solid(&mut d, full(), WHITE);
    // One layer: a grey 150 left half and a grey 250 right half.
    let top = solid(&mut d, IRect::new(0, 0, 20, 40), [150, 150, 150, 255]);
    let right = IRect::new(20, 0, 20, 40);
    if let Some(layer) = d.layer_mut(top) {
        layer.write_canvas8(right, &vec![[250, 250, 250, 255]; right.area()]);
    }
    props(&mut d, top).advanced.blend_if.this[0] = BlendRange {
        lo: 100,
        lo_soft: 200,
        hi_soft: 255,
        hi: 255,
    };
    // Grey 150 is halfway up the ramp: 0.5 * 150 + 0.5 * 255 = 202.5.
    let shown = at(&d, 5, 5);
    assert!(near(shown, [203, 203, 203, 255]), "{shown:?}");
    assert_eq!(at(&d, 30, 5), [250, 250, 250, 255]);
}

#[test]
fn channels_can_be_left_alone() {
    let mut d = canvas();
    solid(&mut d, full(), BLACK);
    let top = solid(&mut d, full(), WHITE);
    props(&mut d, top).advanced.channels = [false, true, true];
    assert_eq!(at(&d, 5, 5), [0, 255, 255, 255]);
    props(&mut d, top).advanced.channels = [false; 3];
    assert_eq!(at(&d, 5, 5), BLACK);
}

fn knockout_scene(knockout: Knockout, fill: f32) -> Document {
    let mut d = canvas();
    solid(&mut d, full(), RED);
    let group = Layer::new(
        d.allocate_id(),
        "Group",
        LayerKind::Group {
            children: Vec::new(),
            expanded: true,
        },
    );
    let g = d.insert_top(group);
    for (color, knocks) in [(BLUE, false), (GREEN, true)] {
        let mut layer = Layer::raster(d.allocate_id(), "Inside");
        let rect = IRect::new(10, 10, 20, 20);
        layer.write_canvas8(rect, &vec![color; rect.area()]);
        if knocks {
            layer.props.advanced.knockout = knockout;
            layer.props.advanced.fill = fill;
        }
        let at_top = d.layer(g).map_or(0, |l| l.children().len());
        d.insert_at(layer, Some(g), at_top);
    }
    d
}

#[test]
fn knockout_without_it_the_blue_layer_stays() {
    let d = knockout_scene(Knockout::None, 0.0);
    assert_eq!(at(&d, 20, 20), BLUE);
}

#[test]
fn shallow_knockout_reveals_what_was_under_the_group() {
    let d = knockout_scene(Knockout::Shallow, 0.0);
    assert_eq!(at(&d, 20, 20), RED);
    assert_eq!(at(&d, 2, 2), RED);
    let half = knockout_scene(Knockout::Shallow, 0.5);
    assert!(near(at(&half, 20, 20), [128, 128, 0, 255]));
}

#[test]
fn deep_knockout_reveals_transparency() {
    let d = knockout_scene(Knockout::Deep, 0.0);
    assert_eq!(at(&d, 20, 20)[3], 0);
    assert_eq!(at(&d, 2, 2), RED);
}
