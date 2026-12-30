//! CMYK pictures: inks laid down, stacked, saved and mended.
//! Black that is only black ink must stay that.

#![allow(clippy::unwrap_used)]

mod inks;

use inks::{H, W, all, filled, id};
use photogon_core::adjust::{Adjustment, straight_curves};
use photogon_core::blend::BlendMode;
use photogon_core::composite::{render_inks, render_out};
use photogon_core::doc::{DropShadow, LayerKind};
use photogon_core::fill::{Fill, GradientFill};
use photogon_core::mode::{ColorMode, ModeRequest};
use photogon_core::paint::{self, BrushSettings, Stroke, StrokeMode};
use photogon_core::tile::InkPx;
use photogon_core::{Depth, Document, IRect, Layer};

/// A white CMYK page whose colors were picked as black ink alone.
fn page() -> (Document, [u8; 4]) {
    let mut doc = Document::new(W as u32, H as u32, Some([255; 4]));
    doc.convert_mode(&ModeRequest::Cmyk).unwrap();
    let mut typed = (*doc.info.typed).clone();
    typed.insert([35, 31, 32], [65535, 65535, 65535, 0]);
    doc.info.typed = std::sync::Arc::new(typed);
    (doc, [35, 31, 32, 255])
}

/// Black ink alone at a place, and nothing of the others.
fn is_black_ink(p: InkPx) -> bool {
    p[..3].iter().all(|v| *v > 0.985) && p[4] < 0.004
}

#[test]
fn black_ink_is_laid_down_as_black_ink() {
    let (mut doc, black) = page();
    let layer = id(&doc);
    let brush = BrushSettings {
        size: 12.0,
        ..BrushSettings::default()
    };
    Stroke::begin(
        &mut doc,
        layer,
        StrokeMode::Paint(black),
        brush,
        (20.0, 20.0),
    )
    .unwrap();
    let there = |d: &Document, x, y| render_inks(d, IRect::new(x, y, 1, 1))[0];
    assert!(
        is_black_ink(there(&doc, 20, 20)),
        "{:?}",
        there(&doc, 20, 20)
    );
    assert!(there(&doc, 50, 40)[4] > 0.98, "the page is bare");
    // At the soft rim there is less black, and still nothing else.
    for x in 20..32 {
        let p = there(&doc, x, 20);
        assert!(p[..3].iter().all(|v| *v > 0.985), "{x}: {p:?}");
    }
    let (mut doc, black) = page();
    paint::fill::bucket(
        &mut doc,
        layer,
        (3, 3),
        black,
        1.0,
        paint::fill::FloodSettings::default(),
    );
    assert!(is_black_ink(there(&doc, 50, 40)));
    let (mut doc, black) = page();
    let fill = Fill::Solid(black);
    let top = Layer::new(doc.allocate_id(), "Fill", LayerKind::Fill(Box::new(fill)));
    let top = doc.insert_top(top);
    assert!(is_black_ink(there(&doc, 5, 5)));
    assert!(doc.rasterize(top));
    assert!(is_black_ink(doc.layer(top).unwrap().read_whole(all())[70]));
}

#[test]
fn a_gradient_from_black_ink_to_paper_uses_no_other_ink() {
    let (mut doc, black) = page();
    let g = GradientFill {
        ramp: photogon_core::fill::ColorRamp::two(black, [255; 4]).modern(),
        ..GradientFill::default()
    };
    let kind = LayerKind::Fill(Box::new(Fill::Gradient(g)));
    let layer = Layer::new(doc.allocate_id(), "Fade", kind);
    doc.insert_top(layer);
    let px = render_inks(&doc, IRect::new(10, 0, 1, H));
    assert!(
        px.iter().all(|p| p[..3].iter().all(|v| *v > 0.98)),
        "{px:?}"
    );
    let k: Vec<f32> = px.iter().map(|p| p[4]).collect();
    assert!((k[0] - k[H as usize - 1]).abs() > 0.9, "{k:?}");
}

#[test]
fn layers_multiply_ink_by_ink_and_shadows_darken() {
    let (mut doc, _) = page();
    let mut top = Layer::raster(doc.allocate_id(), "Top");
    top.pixels = photogon_core::Pixels::new(doc.store());
    top.write_whole(
        IRect::new(10, 10, 20, 20),
        &[[0.5, 1.0, 1.0, 1.0, 0.6]; 400],
    );
    top.props.blend = BlendMode::Multiply;
    let top = doc.insert_top(top);
    let p = render_inks(&doc, IRect::new(15, 15, 1, 1))[0];
    assert!(
        (p[0] - 0.5).abs() < 0.02 && (p[4] - 0.6).abs() < 0.02,
        "{p:?}"
    );
    doc.layer_mut(top).unwrap().props.effects.drop_shadow = vec![DropShadow {
        distance: 6.0,
        size: 2.0,
        ..DropShadow::default()
    }];
    let below = render_inks(&doc, all());
    assert!(below.iter().any(|p| p[4] < 0.6), "a shadow has black ink");
    let seen = render_out(&doc, all());
    assert!(seen.iter().all(|p| p[3] == 1.0));
}

#[test]
fn curves_of_the_black_change_only_the_black() {
    let [mut doc, ..] = filled(Depth::Eight);
    let before = doc.active_layer().unwrap().read_whole(all());
    let mut all_curves = straight_curves();
    all_curves[4] = vec![(0, 0), (128, 60), (255, 255)];
    let curves = Adjustment::Curves(all_curves);
    let id = id(&doc);
    assert!(photogon_core::adjust::apply_to_layer(&mut doc, id, &curves));
    let after = doc.active_layer().unwrap().read_whole(all());
    for (a, b) in before.iter().zip(&after) {
        assert_eq!(a[..4], b[..4]);
    }
    assert!(before.iter().zip(&after).any(|(a, b)| a[4] - b[4] > 0.2));
}

#[test]
fn projects_keep_inks_exactly_and_say_they_are_new() {
    for depth in [Depth::Eight, Depth::Sixteen] {
        let [mut doc, ..] = filled(depth);
        doc.info.typed = page().0.info.typed;
        let bytes = photogon_core::io::project::to_bytes(&doc).unwrap();
        let back = photogon_core::io::project::from_bytes(&bytes).unwrap();
        assert!(back.before.is_none() && back.warnings.is_empty());
        let read = |d: &Document| d.active_layer().unwrap().read_whole(all());
        assert_eq!(read(&doc), read(&back.doc));
        assert_eq!(back.doc.info.typed, doc.info.typed);
    }
}

#[test]
fn a_trip_to_cmyk_and_back_looks_the_same() {
    let mut doc = Document::new(32, 32, Some([255; 4]));
    let layer = id(&doc);
    let px: Vec<[u8; 4]> = (0..1024)
        .map(|i| [100 + (i % 32) as u8 * 2, 120, 90 + (i / 32) as u8 * 2, 255])
        .collect();
    let rect = IRect::new(0, 0, 32, 32);
    doc.layer_mut(layer).unwrap().write_canvas8(rect, &px);
    let before = render_out(&doc, rect);
    for mode in [ModeRequest::Cmyk, ModeRequest::Lab, ModeRequest::Cmyk] {
        doc.convert_mode(&mode).unwrap();
        let seen = render_out(&doc, rect);
        for (a, b) in before.iter().zip(&seen) {
            let off = (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f32::max);
            assert!(off < 0.03, "{mode:?}: {a:?} {b:?}");
        }
    }
    doc.convert_mode(&ModeRequest::Rgb).unwrap();
    assert_eq!(doc.info.mode, ColorMode::Rgb);
}

#[test]
fn healing_mends_a_cmyk_picture_and_leaves_the_rest_alone() {
    let [mut doc, ..] = filled(Depth::Eight);
    let before = doc.active_layer().unwrap().read_whole(all());
    let spot = IRect::new(20, 20, 6, 6);
    let cover = photogon_core::Plane::from_rect(spot, &[255u8; 36], 0);
    let layer = id(&doc);
    assert!(paint::inpaint(
        &mut doc,
        layer,
        &cover,
        &paint::Inpaint::SPOT,
        1.0
    ));
    let after = doc.active_layer().unwrap().read_whole(all());
    let near = spot.inflate(8);
    for (i, (a, b)) in before.iter().zip(&after).enumerate() {
        let (x, y) = (i as i32 % W, i as i32 / W);
        if !near.contains(x, y) {
            assert_eq!(a, b, "{x} {y}");
        }
    }
    assert_ne!(before, after);
}
