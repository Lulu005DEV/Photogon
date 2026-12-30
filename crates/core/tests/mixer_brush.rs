//! 0.3 Phase 19.4: the Mixer Brush and its two wells.

#![allow(clippy::unwrap_used)]

use photogon_core::color::to_f32;
use photogon_core::paint::{BrushSettings, Mixer, Mixing, Pen, StrokeKit, Wells};
use photogon_core::{Document, IRect, Layer, LayerId, Rgba8};

const RED: Rgba8 = [220, 30, 30, 255];
const BLUE: Rgba8 = [30, 30, 220, 255];

/// White on the left, blue from x = 200.
fn page() -> (Document, LayerId) {
    let mut doc = Document::new(600, 100, None);
    let id = doc.active.unwrap();
    let px: Vec<_> = (0..600 * 100)
        .map(|i| to_f32(if i % 600 < 200 { [255; 4] } else { BLUE }))
        .collect();
    doc.layer_mut(id)
        .unwrap()
        .pixels
        .write_rect(IRect::new(0, 0, 600, 100), &px);
    (doc, id)
}

fn brush() -> BrushSettings {
    BrushSettings {
        size: 40.0,
        hardness: 1.0,
        ..BrushSettings::default()
    }
}

fn stroke(
    doc: &mut Document,
    id: LayerId,
    how: Mixing,
    wells: Wells,
    (from, to): (f32, f32),
) -> Wells {
    let kit = StrokeKit::default();
    let mut m = Mixer::begin(doc, id, brush(), kit, (how, wells), (from, 50.0)).unwrap();
    m.line_to(doc, (to, 50.0), Pen::default());
    m.finish(doc).0
}

fn at(doc: &Document, id: LayerId, x: i32) -> Rgba8 {
    doc.layer(id).unwrap().pixels.get8(x, 50)
}

const DRY: Mixing = Mixing {
    wet: 0.0,
    load: 1.0,
    mix: 0.9,
    flow: 1.0,
    all_layers: false,
};

#[test]
fn a_dry_brush_only_lays_its_own_paint_and_does_not_mix() {
    let (mut doc, id) = page();
    let wells = stroke(&mut doc, id, DRY, Wells::solid(RED, 40.0), (60.0, 400.0));
    assert_eq!(at(&doc, id, 100), RED);
    assert_eq!(at(&doc, id, 390), RED);
    assert_eq!(wells.color(), RED);
}

#[test]
fn a_wet_one_drags_the_paint_of_the_canvas_along_and_wetter_further() {
    // How far white is still seen beyond the edge at 200.
    let reach = |wet: f32| {
        let (mut doc, id) = page();
        let how = Mixing {
            wet,
            mix: 1.0,
            ..DRY
        };
        stroke(&mut doc, id, how, Wells::solid(RED, 40.0), (60.0, 560.0));
        (200..560)
            .take_while(|&x| at(&doc, id, x)[1] > 60)
            .last()
            .unwrap_or(200)
    };
    let (little, much) = (reach(0.3), reach(1.0));
    assert!(little > 202 && much > little + 8, "{little} {much}");
}

#[test]
fn mix_sets_how_much_comes_from_the_canvas() {
    let red = |mix: f32| {
        let (mut doc, id) = page();
        let how = Mixing {
            wet: 0.5,
            mix,
            ..DRY
        };
        stroke(&mut doc, id, how, Wells::solid(RED, 40.0), (300.0, 500.0));
        i32::from(at(&doc, id, 450)[0])
    };
    assert_eq!(red(0.0), 220);
    let half = red(0.5);
    assert!(half < 200 && half > 60, "{half}");
    assert!(red(1.0) <= 31, "all of it comes from the canvas");
}

#[test]
fn with_little_paint_it_runs_dry_and_is_loaded_again() {
    let (mut doc, id) = page();
    let how = Mixing { load: 0.05, ..DRY };
    let mut wells = stroke(&mut doc, id, how, Wells::solid(RED, 40.0), (220.0, 580.0));
    assert_eq!(at(&doc, id, 225), RED);
    assert_eq!(at(&doc, id, 570), BLUE, "dry by then");
    // What is left on the brush paints no more.
    let (mut doc, id) = page();
    stroke(&mut doc, id, how, wells.clone(), (220.0, 240.0));
    assert_eq!(at(&doc, id, 225), BLUE);
    wells.load();
    stroke(&mut doc, id, how, wells, (220.0, 240.0));
    assert_eq!(at(&doc, id, 225), RED);
}

#[test]
fn it_can_be_loaded_with_a_piece_of_the_picture_or_its_mean_color() {
    let (mut doc, id) = page();
    let wells = Wells::sample(&doc, Some(id), (200.0, 50.0), 40.0);
    let one = wells.clone().mixed();
    let [r, _, b, _] = one.color();
    assert!((120..170).contains(&r) && b > 225, "{:?}", one.color());
    // Laid down on another layer it shows both colors, side by side.
    let empty = doc.allocate_id();
    doc.insert_top(Layer::raster(empty, "Empty"));
    let mut m = Mixer::begin(
        &mut doc,
        empty,
        brush(),
        StrokeKit::default(),
        (DRY, wells),
        (100.0, 50.0),
    )
    .unwrap();
    m.line_to(&mut doc, (100.0, 50.0), Pen::default());
    m.finish(&mut doc);
    let (left, right) = (at(&doc, empty, 90), at(&doc, empty, 112));
    assert_eq!((left, right), ([255; 4], BLUE));
}

#[test]
fn it_can_pick_up_from_all_layers_and_a_clean_brush_has_nothing_of_it() {
    let (mut doc, id) = page();
    let empty = doc.allocate_id();
    doc.insert_top(Layer::raster(empty, "Empty"));
    let how = Mixing {
        wet: 1.0,
        mix: 1.0,
        ..DRY
    };
    let red = Wells::solid(RED, 40.0);
    stroke(&mut doc, empty, how, red.clone(), (100.0, 180.0));
    assert_eq!(at(&doc, empty, 150)[3], 0, "nothing on this layer to take");
    let all = Mixing {
        all_layers: true,
        ..how
    };
    let mut used = stroke(&mut doc, empty, all, red.clone(), (100.0, 180.0));
    assert_eq!(at(&doc, empty, 150), [255; 4]);
    assert_eq!(at(&doc, id, 150), [255; 4], "the layer below is as it was");
    assert_ne!(used, red);
    used.clean();
    used.load();
    assert_eq!(used, red);
}

#[test]
fn a_selection_holds_it_and_a_locked_layer_refuses() {
    let (mut doc, id) = page();
    let mut chosen = photogon_core::Plane::new(0u8);
    chosen.write_rect(IRect::new(300, 0, 100, 100), &[255; 10_000]);
    doc.selection = Some(chosen);
    stroke(&mut doc, id, DRY, Wells::solid(RED, 40.0), (220.0, 500.0));
    assert_eq!([250, 350, 450].map(|x| at(&doc, id, x)), [BLUE, RED, BLUE]);
    doc.layer_mut(id).unwrap().props.locks.pixels = true;
    let kit = StrokeKit::default();
    let paint = (DRY, Wells::solid(RED, 40.0));
    assert!(Mixer::begin(&mut doc, id, brush(), kit, paint, (50.0, 50.0)).is_none());
}
