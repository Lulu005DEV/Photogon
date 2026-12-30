//! Protect Detail, Protect Tones, Vibrance, blend modes and Sample All
//! Layers of the touch-up tools.

#![allow(clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::paint::{
    BrushSettings, Carry, CloneSource, Effect, Scope, Smear, Stroke, StrokeKit, StrokeMode, Tonal,
};
use photogon_core::{Document, Layer, LayerId};

/// A 640 by 420 layer painted by `f`.
fn picture(f: impl Fn(i32, i32) -> [u8; 4]) -> (Document, LayerId) {
    let mut doc = Document::new(640, 420, None);
    let id = match doc.active {
        Some(id) => id,
        None => {
            let layer = Layer::raster(doc.allocate_id(), "Picture");
            doc.insert_top(layer)
        }
    };
    doc.active = Some(id);
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..420 {
        for x in 0..640 {
            layer.pixels.set8(x, y, f(x, y));
        }
    }
    (doc, id)
}

fn empty_on_top(doc: &mut Document) -> LayerId {
    let layer = Layer::raster(doc.allocate_id(), "Top");
    let id = doc.insert_top(layer);
    doc.active = Some(id);
    id
}

fn px(doc: &Document, id: LayerId, x: i32, y: i32) -> [u8; 4] {
    doc.layer(id).unwrap().pixels.get8(x, y)
}

fn brush() -> BrushSettings {
    BrushSettings {
        size: 60.0,
        hardness: 1.0,
        ..BrushSettings::default()
    }
}

fn run(doc: &mut Document, id: LayerId, e: Effect, b: BrushSettings, kit: StrokeKit) {
    let from = (200.0, 200.0);
    let mut s = Stroke::begin_with(doc, id, StrokeMode::Effect(e), b, kit, from).unwrap();
    s.line_to(doc, (440.0, 200.0));
    s.finish(doc);
}

fn gentle() -> StrokeKit {
    StrokeKit {
        gentle: true,
        ..StrokeKit::default()
    }
}

#[test]
fn protect_detail_keeps_sharpening_from_making_a_halo() {
    let edge = |x: i32, _: i32| {
        if x < 320 {
            [100, 100, 100, 255]
        } else {
            [160, 160, 160, 255]
        }
    };
    let (mut hard, id) = picture(edge);
    run(
        &mut hard,
        id,
        Effect::Sharpen,
        brush(),
        StrokeKit::default(),
    );
    assert!(px(&hard, id, 319, 200)[0] < 70, "a halo without it");
    let (mut soft, id) = picture(edge);
    run(&mut soft, id, Effect::Sharpen, brush(), gentle());
    let (l, r) = (px(&soft, id, 319, 200)[0], px(&soft, id, 320, 200)[0]);
    assert!(
        (88..100).contains(&l) && (161..=172).contains(&r),
        "{l} {r}"
    );
}

#[test]
fn protect_tones_keeps_the_hue_and_leaves_white_and_black_alone() {
    let (mut doc, id) = picture(|_, _| [200, 80, 40, 255]);
    run(
        &mut doc,
        id,
        Effect::Dodge(Tonal::Midtones),
        brush(),
        gentle(),
    );
    let p = px(&doc, id, 320, 200).map(f32::from);
    // A plain dodge pulls every channel towards white and dulls the colour.
    let (mut other, id2) = picture(|_, _| [200, 80, 40, 255]);
    run(
        &mut other,
        id2,
        Effect::Dodge(Tonal::Midtones),
        brush(),
        StrokeKit::default(),
    );
    let q = px(&other, id2, 320, 200).map(f32::from);
    let light = |p: [f32; 4]| 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2];
    assert!(light(p) > 120.0, "lighter: {p:?}");
    let strong = |p: [f32; 4]| (p[0] - p[2]) / p[0];
    assert!(strong(p) > strong(q), "{p:?} keeps more color than {q:?}");
    let (mut white, id) = picture(|_, _| [252, 252, 252, 255]);
    run(
        &mut white,
        id,
        Effect::Burn(Tonal::Highlights),
        brush(),
        gentle(),
    );
    let v = px(&white, id, 320, 200)[0];
    assert!((60..252).contains(&v));
}

#[test]
fn vibrance_spares_colors_that_are_already_strong() {
    let run_on = |c: [u8; 4], kit: StrokeKit| {
        let (mut doc, id) = picture(|_, _| c);
        run(&mut doc, id, Effect::Sponge(true), brush(), kit);
        let p = px(&doc, id, 320, 200);
        i32::from(*p[..3].iter().max().unwrap()) - i32::from(*p[..3].iter().min().unwrap())
    };
    let (strong, weak) = ([220, 60, 40, 255], [150, 130, 120, 255]);
    let grew = |c: [u8; 4], kit| run_on(c, kit) - (i32::from(c[0]) - i32::from(c[2]));
    assert!(grew(strong, gentle()) < grew(strong, StrokeKit::default()));
    assert!(grew(weak, gentle()) > 18, "weak colors still gain");
}

#[test]
fn blur_can_work_from_all_layers_onto_an_empty_one() {
    let (mut doc, below) = picture(|x, _| if x < 320 { [0, 0, 0, 255] } else { [255; 4] });
    let top = empty_on_top(&mut doc);
    let kit = StrokeKit {
        seen: Scope::PICTURE.picture(&doc, top).map(Box::new),
        ..StrokeKit::default()
    };
    run(&mut doc, top, Effect::Blur, brush(), kit);
    let p = px(&doc, top, 320, 200);
    assert!(p[3] == 255 && (100..200).contains(&p[0]), "{p:?}");
    assert_eq!(
        px(&doc, below, 320, 200),
        [255; 4],
        "the layer below is untouched"
    );
    assert_eq!(px(&doc, top, 320, 100)[3], 0);
}

#[test]
fn blur_and_clone_follow_the_blend_mode() {
    let edge = |x: i32, _: i32| {
        if x < 320 {
            [40, 40, 40, 255]
        } else {
            [220, 220, 220, 255]
        }
    };
    let (mut doc, id) = picture(edge);
    let darken = BrushSettings {
        blend: BlendMode::Darken,
        ..brush()
    };
    run(&mut doc, id, Effect::Blur, darken, StrokeKit::default());
    assert_eq!(px(&doc, id, 319, 200)[0], 40, "nothing gets lighter");
    assert!(
        px(&doc, id, 320, 200)[0] < 200,
        "light pixels do get darker"
    );
    let (mut doc, id) = picture(edge);
    let from = CloneSource::layer(&doc, id, (-200, 0)).unwrap();
    let lighten = BrushSettings {
        blend: BlendMode::Lighten,
        ..brush()
    };
    let mode = StrokeMode::Clone(Box::new(from));
    Stroke::begin(&mut doc, id, mode, lighten, (400.0, 200.0)).unwrap();
    assert_eq!(px(&doc, id, 400, 200)[0], 220, "a darker copy does nothing");
}

#[test]
fn restoring_brings_clear_places_back_too() {
    let (mut doc, id) = picture(|x, _| if x < 320 { [0; 4] } else { [10, 200, 30, 255] });
    let from = CloneSource::layer(&doc, id, (0, 0)).unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..420 {
        for x in 0..640 {
            layer.pixels.set8(x, y, [255, 0, 0, 255]);
        }
    }
    let mode = StrokeMode::Restore(Box::new(from));
    let mut s = Stroke::begin(&mut doc, id, mode, brush(), (250.0, 200.0)).unwrap();
    s.line_to(&mut doc, (400.0, 200.0));
    assert_eq!(px(&doc, id, 280, 200)[3], 0);
    assert_eq!(px(&doc, id, 380, 200), [10, 200, 30, 255]);
    assert_eq!(px(&doc, id, 380, 100), [255, 0, 0, 255]);
}

#[test]
fn finger_painting_starts_with_the_given_color_and_smudge_sees_all_layers() {
    let (mut doc, id) = picture(|_, _| [255; 4]);
    let red = Some([255, 0, 0, 255]);
    let b = brush();
    let mut s = Smear::begin(&mut doc, id, b, Carry::smudge(0.6), red, (200.0, 200.0)).unwrap();
    s.line_to(&mut doc, (440.0, 200.0));
    let (near, far) = (px(&doc, id, 205, 200)[1], px(&doc, id, 435, 200)[1]);
    assert!(
        near < 130 && far > near + 60,
        "red that runs out: {near} {far}"
    );
    let (mut doc, _) = picture(|x, _| if x < 320 { [0, 0, 255, 255] } else { [255; 4] });
    let top = empty_on_top(&mut doc);
    let carry = Carry::smudge(0.95);
    let mut s = Smear::begin_with(&mut doc, top, b, carry, None, (280.0, 200.0), true).unwrap();
    s.line_to(&mut doc, (400.0, 200.0));
    let p = px(&doc, top, 350, 200);
    assert!(
        p[3] > 200 && p[0] < 200,
        "blue dragged onto the empty layer: {p:?}"
    );
}
