//! 0.3 Phase 19.7: only the changed part of a tile is drawn again, and the
//! picture is the same as if all of it had been.

#![allow(clippy::unwrap_used)]

use photogon_core::cms::ViewAids;
use photogon_core::composite::{dirty_parts_for, flatten, render_parts};
use photogon_core::doc::{Glow, LayerEffects, Shadow};
use photogon_core::paint::{BrushSettings, Stroke, StrokeMode};
use photogon_core::{Document, Layer, LayerId, Rgba8};

fn page(effects: LayerEffects) -> (Document, LayerId) {
    let mut doc = Document::new(700, 500, Some([240, 230, 200, 255]));
    let mut layer = Layer::raster(doc.allocate_id(), "Paint");
    layer.props.offset = (13, -7);
    layer.props.effects = effects;
    let id = doc.insert_top(layer);
    (doc, id)
}

/// Paints a few moves; after each, what is drawn of the changed parts is laid
/// over the picture from before.
fn check(effects: LayerEffects, erase: bool) -> usize {
    let (mut doc, id) = page(effects);
    let brush = BrushSettings {
        size: 60.0,
        hardness: 0.3,
        ..BrushSettings::default()
    };
    let paint = StrokeMode::Paint([20, 90, 200, 255]);
    let mut s = Stroke::begin(&mut doc, id, paint, brush, (100.0, 100.0)).unwrap();
    s.line_to(&mut doc, (600.0, 400.0));
    s.finish(&mut doc);
    let mode = if erase {
        StrokeMode::Erase
    } else {
        StrokeMode::Paint([200, 30, 30, 255])
    };
    let mut shown: Vec<Rgba8> = flatten(&doc);
    let mut before = doc.clone();
    let mut drawn = 0;
    let mut s = Stroke::begin(&mut doc, id, mode, brush, (250.0, 250.0)).unwrap();
    for n in 1..8 {
        let to = (250.0 + n as f32 * 35.0, 250.0 - (n % 3) as f32 * 40.0);
        s.line_to(&mut doc, to);
        let aids = ViewAids::default();
        let parts = dirty_parts_for(Some(&before), &doc, &aids);
        for t in render_parts(&doc, &parts, None, &aids) {
            drawn += t.pixels.len();
            for (i, px) in t.pixels.iter().enumerate() {
                let (x, y) = (
                    t.rect.x + i as i32 % t.rect.w,
                    t.rect.y + i as i32 / t.rect.w,
                );
                shown[(y * 700 + x) as usize] = *px;
            }
        }
        assert!(shown == flatten(&doc), "after move {n}");
        before = doc.clone();
    }
    drawn
}

#[test]
fn parts_add_up_to_the_whole_picture() {
    let plain = check(LayerEffects::default(), false);
    assert!(plain < 7 * 256 * 256 * 2, "and it is little: {plain}");
    check(LayerEffects::default(), true);
}

#[test]
fn styles_that_reach_out_are_drawn_again_as_far_as_they_reach() {
    let effects = LayerEffects {
        drop_shadow: vec![Shadow::default()],
        outer_glow: Some(Glow::default()),
        ..LayerEffects::default()
    };
    check(effects.clone(), false);
    check(effects, true);
}
