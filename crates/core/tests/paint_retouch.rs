//! Blur, Sharpen, Dodge, Burn, Sponge, Smudge and the basic Mixer Brush.

#![allow(clippy::unwrap_used)]

mod support_brush;

use photogon_core::Document;
use photogon_core::color::WHITE;
use photogon_core::paint::{
    BrushSettings, Carry, Effect, Mixer, Mixing, Pen, Smear, StrokeKit, StrokeMode, Tonal, Wells,
};
use support_brush::{brush, draw_with};

fn px(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    doc.active_layer().unwrap().pixels.get8(x, y)
}

/// Dark left half, light right half.
fn edge(dark: u8, light: u8) -> (Document, photogon_core::LayerId) {
    let mut doc = Document::new(60, 30, Some(WHITE));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..30 {
        for x in 0..60 {
            let v = if x < 30 { dark } else { light };
            layer.pixels.set8(x, y, [v, v, v, 255]);
        }
    }
    (doc, id)
}

fn stroke(doc: &mut Document, id: photogon_core::LayerId, e: Effect, size: f32) {
    let settings = BrushSettings {
        opacity: 1.0,
        ..brush(size)
    };
    let mode = StrokeMode::Effect(e);
    let along = [(5.0, 15.0), (55.0, 15.0)];
    draw_with(doc, id, settings, StrokeKit::default(), mode, &along);
}

#[test]
fn blur_softens_an_edge_and_leaves_flat_areas_alone() {
    let (mut doc, id) = edge(0, 255);
    stroke(&mut doc, id, Effect::Blur, 10.0);
    let (left, right) = (px(&doc, 29, 15)[0], px(&doc, 30, 15)[0]);
    assert!(left > 20 && right < 235, "edge softened: {left} {right}");
    assert_eq!(px(&doc, 10, 15)[0], 0, "flat dark stays dark");
    assert_eq!(px(&doc, 50, 15)[0], 255, "flat light stays light");
    assert_eq!(px(&doc, 29, 2)[0], 0, "out of the brush's reach");
}

#[test]
fn blur_at_the_canvas_border_does_not_fade_to_clear() {
    let (mut doc, id) = edge(120, 120);
    stroke(&mut doc, id, Effect::Blur, 40.0);
    assert_eq!(px(&doc, 5, 15), [120, 120, 120, 255]);
    assert_eq!(px(&doc, 0, 15)[3], 255);
}

#[test]
fn sharpen_exaggerates_an_edge() {
    let (mut doc, id) = edge(100, 150);
    stroke(&mut doc, id, Effect::Sharpen, 40.0);
    assert!(px(&doc, 29, 15)[0] < 100, "dark side gets darker");
    assert!(px(&doc, 30, 15)[0] > 150, "light side gets lighter");
    assert_eq!(px(&doc, 10, 15)[0], 100);
}

#[test]
fn dodge_and_burn_follow_the_tone_range() {
    let (mut doc, id) = edge(128, 250);
    stroke(&mut doc, id, Effect::Dodge(Tonal::Midtones), 40.0);
    assert!(px(&doc, 10, 15)[0] > 150, "midtones lifted");
    assert!(px(&doc, 50, 15)[0] >= 250, "light areas barely change");
    let (mut doc, id) = edge(10, 245);
    stroke(&mut doc, id, Effect::Burn(Tonal::Highlights), 40.0);
    assert!(px(&doc, 50, 15)[0] < 200, "highlights pulled down");
    assert!(px(&doc, 10, 15)[0] <= 10, "shadows hardly move");
}

#[test]
fn sponge_changes_saturation_and_leaves_clear_pixels_alone() {
    let mut doc = Document::new(60, 30, Some([200, 60, 60, 255]));
    let id = doc.active.unwrap();
    stroke(&mut doc, id, Effect::Sponge(false), 40.0);
    let grey = px(&doc, 20, 15);
    let spread = |p: [u8; 4]| p[0].abs_diff(p[1]).max(p[1].abs_diff(p[2]));
    assert!(spread(grey) < 5, "desaturated to gray: {grey:?}");
    let mut doc = Document::new(60, 30, Some([200, 120, 120, 255]));
    let id = doc.active.unwrap();
    stroke(&mut doc, id, Effect::Sponge(true), 40.0);
    assert!(spread(px(&doc, 20, 15)) > spread([200, 120, 120, 255]));
    let mut clear = Document::new(60, 30, None);
    let layer = photogon_core::Layer::raster(clear.allocate_id(), "x");
    let id = clear.insert_top(layer);
    clear.active = Some(id);
    stroke(&mut clear, id, Effect::Dodge(Tonal::Midtones), 40.0);
    assert_eq!(px(&clear, 20, 15), [0, 0, 0, 0]);
}

#[test]
fn smudge_drags_a_colour_into_its_neighbour_and_fades() {
    let mut doc = Document::new(80, 30, Some(WHITE));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..30 {
        for x in 0..80 {
            let c = if x < 30 {
                [220, 20, 20, 255]
            } else {
                [20, 20, 220, 255]
            };
            layer.pixels.set8(x, y, c);
        }
    }
    let mut s = Smear::begin(
        &mut doc,
        id,
        brush(16.0),
        Carry::smudge(0.8),
        None,
        (20.0, 15.0),
    )
    .unwrap();
    s.line_to(&mut doc, (60.0, 15.0));
    let near = px(&doc, 34, 15);
    let far = px(&doc, 58, 15);
    assert!(near[0] > 100, "red was dragged in: {near:?}");
    assert!(far[0] < near[0], "and the trail fades: {far:?} vs {near:?}");
    assert_eq!(px(&doc, 70, 15), [20, 20, 220, 255], "beyond the stroke");
    assert_eq!(px(&doc, 40, 2), [20, 20, 220, 255], "beside the stroke");
    assert!(s.touched.w > 30);
}

#[test]
fn smudging_into_empty_space_keeps_the_colour_and_thins_the_alpha() {
    let mut doc = Document::new(80, 30, None);
    let layer = photogon_core::Layer::raster(doc.allocate_id(), "Paint");
    let id = doc.insert_top(layer);
    doc.active = Some(id);
    let l = doc.layer_mut(id).unwrap();
    for y in 0..30 {
        for x in 0..30 {
            l.pixels.set8(x, y, [200, 40, 40, 255]);
        }
    }
    let mut s = Smear::begin(
        &mut doc,
        id,
        brush(16.0),
        Carry::smudge(0.9),
        None,
        (20.0, 15.0),
    )
    .unwrap();
    s.line_to(&mut doc, (60.0, 15.0));
    let (near, far) = (px(&doc, 36, 15), px(&doc, 64, 15));
    assert!(near[3] > 0, "the color was dragged out: {near:?}");
    assert!(far[3] < near[3], "and thins towards the end: {far:?}");
    assert!(
        near[0] > 150 && near[1] < 80,
        "still red, not darkened: {near:?}"
    );
}

#[test]
fn the_mixer_paints_its_colour_and_picks_up_the_canvas() {
    let green = [30, 200, 30, 255];
    let run = |wet: f32| {
        let mut doc = Document::new(80, 30, Some([230, 230, 230, 255]));
        let id = doc.active.unwrap();
        let how = Mixing {
            wet,
            load: 1.0,
            mix: 0.5,
            flow: 0.8,
            all_layers: false,
        };
        let paint = (how, Wells::solid(green, 16.0));
        let kit = StrokeKit::default();
        let mut m = Mixer::begin(&mut doc, id, brush(16.0), kit, paint, (10.0, 15.0)).unwrap();
        m.line_to(&mut doc, (70.0, 15.0), Pen::default());
        px(&doc, 60, 15)
    };
    let dry = run(0.0);
    let wet = run(1.0);
    assert!(
        dry[1] > 150 && dry[0] < 100,
        "dry brush stays green: {dry:?}"
    );
    assert!(
        wet[0] > dry[0],
        "a wet brush has picked up the gray: {wet:?}"
    );
}

#[test]
fn locked_layers_and_selections_hold_the_smear_back() {
    let (mut doc, id) = edge(0, 255);
    doc.layer_mut(id).unwrap().props.locks.pixels = true;
    assert!(
        Smear::begin(
            &mut doc,
            id,
            brush(10.0),
            Carry::smudge(0.5),
            None,
            (5.0, 5.0)
        )
        .is_none()
    );
    doc.layer_mut(id).unwrap().props.locks.pixels = false;
    doc.selection = Some(photogon_core::tile::Plane::new(0));
    let mut s = Smear::begin(
        &mut doc,
        id,
        brush(20.0),
        Carry::smudge(0.9),
        None,
        (20.0, 15.0),
    )
    .unwrap();
    s.line_to(&mut doc, (45.0, 15.0));
    assert_eq!(px(&doc, 35, 15)[0], 255, "nothing selected, nothing moved");
    stroke(&mut doc, id, Effect::Blur, 40.0);
    assert_eq!(px(&doc, 29, 15)[0], 0);
}
