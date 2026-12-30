//! Which layers the sampling tools see, and how much they average.

#![allow(clippy::unwrap_used)]

use photogon_core::adjust::Adjustment;
use photogon_core::doc::LayerKind;
use photogon_core::paint::{SAMPLE_SIZES, SampleFrom, Scope, sample_scoped};
use photogon_core::{Document, Layer, LayerId};

fn picture(f: impl Fn(i32, i32) -> [u8; 4]) -> (Document, LayerId) {
    let mut doc = Document::new(640, 420, None);
    let layer = Layer::raster(doc.allocate_id(), "Picture");
    let id = doc.insert_top(layer);
    doc.active = Some(id);
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..420 {
        for x in 0..640 {
            layer.pixels.set8(x, y, f(x, y));
        }
    }
    (doc, id)
}

fn grey(v: i32) -> [u8; 4] {
    let v = v.clamp(0, 255) as u8;
    [v, v, v, 255]
}

#[test]
fn a_scope_sees_the_layers_it_names() {
    let (mut doc, low) = picture(|_, _| [255, 0, 0, 255]);
    let add = |doc: &mut Document, name: &str, c: Option<[u8; 4]>| {
        let mut layer = Layer::raster(doc.allocate_id(), name);
        if let Some(c) = c {
            for y in 0..420 {
                for x in 0..640 {
                    layer.pixels.set8(x, y, c);
                }
            }
        }
        doc.insert_top(layer)
    };
    let invert = {
        let id = doc.allocate_id();
        let mut layer = Layer::raster(id, "Invert");
        layer.props.kind = LayerKind::Adjustment(Box::new(Adjustment::Invert));
        doc.insert_top(layer)
    };
    let mid = add(&mut doc, "Mid", None);
    let _high = add(&mut doc, "High", Some([0, 0, 255, 255]));
    doc.active = Some(mid);
    let at = |doc: &Document, from, no_adjustments| {
        let scope = Scope {
            from,
            no_adjustments,
        };
        sample_scoped(doc, 300, 200, 5, scope)
    };
    use SampleFrom as F;
    assert_eq!(
        at(&doc, F::Current, false),
        None,
        "an empty layer has no color"
    );
    assert_eq!(
        at(&doc, F::Below, false),
        Some([0, 255, 255, 255]),
        "inverted red"
    );
    assert_eq!(at(&doc, F::Below, true), Some([255, 0, 0, 255]));
    assert_eq!(at(&doc, F::All, false), Some([0, 0, 255, 255]));
    assert!(
        doc.layer(invert).unwrap().props.visible,
        "the document keeps its layers"
    );
    doc.active = Some(low);
    assert_eq!(at(&doc, F::Below, false), Some([255, 0, 0, 255]));
}

#[test]
fn the_largest_sample_averages_a_hundred_and_one_pixels() {
    let (doc, _) = picture(|x, _| if x < 320 { grey(0) } else { grey(200) });
    let at = |size| sample_scoped(&doc, 320, 200, size, Scope::LAYER).unwrap()[0];
    assert_eq!(SAMPLE_SIZES.last(), Some(&101));
    assert_eq!(at(1), 200);
    assert_eq!(at(101), 101, "51 of 101 columns are light");
}
