//! No filter may stop where a layer's own pixels do: what it moves or blurs
//! goes on over the clear pixels around them.

#![allow(clippy::unwrap_used)]

use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::filter::{Filter, apply_to_layer};
use photogon_core::{Document, IRect, LayerId};

const SIDE: i32 = 160;

/// Something of several colors in the middle of a clear layer. With `corners`
/// there is a trace of something in the corners too, so that the layer's own
/// pixels take up all of the canvas.
fn scene(corners: bool) -> (Document, LayerId) {
    let mut doc = Document::new(SIDE as u32, SIDE as u32, None);
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 55..105 {
        for x in 50..110 {
            let color = [
                (x * 2) as u8,
                (y * 2) as u8,
                if (x / 8 + y / 8) % 2 == 0 { 40 } else { 220 },
                255,
            ];
            layer.pixels.set8(x, y, color);
        }
    }
    if corners {
        layer.pixels.set8(0, 0, [128, 128, 128, 1]);
        layer.pixels.set8(SIDE - 1, SIDE - 1, [128, 128, 128, 1]);
    }
    (doc, id)
}

fn filtered(filter: Filter, corners: bool) -> Vec<[f32; 4]> {
    let (mut doc, id) = scene(corners);
    apply_to_layer(&mut doc, id, filter);
    let all = doc
        .layer(id)
        .unwrap()
        .read_canvas(IRect::new(0, 0, SIDE, SIDE));
    all.into_iter()
        .map(|p| [p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]])
        .collect()
}

#[test]
fn no_filter_stops_where_the_layers_own_pixels_do() {
    let mut wrong = Vec::new();
    for kind in FxKind::ALL {
        let filter = Filter::Fx(Fx::new(*kind));
        let (own, all) = (filtered(filter, false), filtered(filter, true));
        let differ = |(a, b): &(&[f32; 4], &[f32; 4])| (0..4).any(|k| (a[k] - b[k]).abs() > 0.05);
        // The traces in the corners themselves make a few.
        let off = own.iter().zip(&all).filter(differ).count();
        if off > 4 {
            wrong.push(format!("{kind:?}: {off}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
