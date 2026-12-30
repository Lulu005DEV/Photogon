//! Solid, gradient and pattern fill layers.

#![allow(clippy::unwrap_used)]

use photogon_core::color::{BLACK, WHITE};
use photogon_core::composite::render_display;
use photogon_core::doc::{LayerKind, Outline, StrokeFill, StrokePosition};
use photogon_core::fill::{ColorRamp, Fill, GradientFill, PatternFill, PatternRef};
use photogon_core::io::{project, psd};
use photogon_core::transform::{crop, resize_image};
use photogon_core::{Document, IRect, Layer, LayerId};

const RED: [u8; 4] = [255, 0, 0, 255];

fn px(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    render_display(doc, IRect::new(x, y, 1, 1))[0]
}

fn with_fill(fill: Fill) -> (Document, LayerId) {
    let mut doc = Document::new(64, 48, Some(WHITE));
    let layer = Layer::new(doc.allocate_id(), "Fill 1", LayerKind::Fill(Box::new(fill)));
    let id = doc.insert_top(layer);
    (doc, id)
}

fn left_to_right() -> Fill {
    Fill::Gradient(GradientFill {
        ramp: ColorRamp::two(BLACK, WHITE),
        angle: 0.0,
        ..GradientFill::default()
    })
}

#[test]
fn a_solid_fill_covers_the_page_and_a_mask_cuts_it() {
    let (mut doc, id) = with_fill(Fill::Solid(RED));
    assert_eq!(px(&doc, 3, 3), RED);
    assert_eq!(px(&doc, 60, 40), RED);
    let mask = photogon_core::Plane::new(0u8);
    doc.layer_mut(id).unwrap().mask = Some(mask);
    assert_eq!(px(&doc, 3, 3), WHITE, "the mask hides the fill");
    doc.layer_mut(id).unwrap().props.mask_disabled = true;
    assert_eq!(px(&doc, 3, 3), RED);
}

#[test]
fn a_gradient_spans_the_canvas_and_follows_a_crop_and_a_resize() {
    let (mut doc, _) = with_fill(left_to_right());
    let (left, right) = (px(&doc, 0, 20), px(&doc, 63, 20));
    assert!(left[0] < 12 && right[0] > 243, "{left:?} {right:?}");

    assert!(crop(&mut doc, IRect::new(16, 0, 32, 48), true));
    let (left, right) = (px(&doc, 0, 20), px(&doc, 31, 20));
    assert!(
        left[0] < 12 && right[0] > 243,
        "after crop {left:?} {right:?}"
    );

    let mut fonts = photogon_core::text::FontLibrary::new(Vec::new());
    assert!(resize_image(&mut doc, 128, 96, &mut fonts));
    let (left, right) = (px(&doc, 0, 40), px(&doc, 127, 40));
    assert!(
        left[0] < 8 && right[0] > 247,
        "after resize {left:?} {right:?}"
    );
}

#[test]
fn opacity_and_blend_apply_like_any_layer() {
    let (mut doc, id) = with_fill(Fill::Solid(BLACK));
    doc.layer_mut(id).unwrap().props.opacity = 0.5;
    let p = px(&doc, 10, 10);
    assert!((125..=130).contains(&p[0]), "{p:?}");
}

#[test]
fn a_style_on_a_fill_layer_draws_along_the_canvas_edge() {
    let (mut doc, id) = with_fill(Fill::Solid(RED));
    let line = Outline {
        size: 3.0,
        position: StrokePosition::Inside,
        color: [0, 0, 255, 255],
        fill: StrokeFill::Color,
        ..Outline::default()
    };
    doc.layer_mut(id).unwrap().props.effects.stroke.push(line);
    assert_eq!(px(&doc, 32, 24), RED);
    assert_ne!(px(&doc, 32, 0), RED, "the stroke runs inside the edge");
}

#[test]
fn a_pattern_fill_uses_the_documents_own_pattern_and_survives_a_merge() {
    let mut doc = Document::new(32, 32, Some(WHITE));
    let tile = vec![RED, [0, 255, 0, 255], [0, 0, 255, 255], BLACK];
    let n = doc.define_pattern("Four", 2, 2, tile).unwrap();
    let fill = Fill::Pattern(PatternFill {
        pattern: PatternRef::Doc(n),
        scale: 100.0,
        phase: (0, 0),
        ..PatternFill::default()
    });
    let layer = Layer::new(doc.allocate_id(), "Pat", LayerKind::Fill(Box::new(fill)));
    let id = doc.insert_top(layer);
    let before: Vec<_> = (0..4).map(|i| px(&doc, i % 2, i / 2)).collect();
    assert_ne!(before[0], before[1], "the pattern shows, not a fallback");
    let merged = doc.merge_down(id).unwrap();
    assert!(matches!(
        doc.layer(merged).unwrap().props.kind,
        LayerKind::Raster
    ));
    let after: Vec<_> = (0..4).map(|i| px(&doc, i % 2, i / 2)).collect();
    assert_eq!(before, after);
}

#[test]
fn rasterize_keeps_the_picture_and_drops_the_fill() {
    let (mut doc, id) = with_fill(left_to_right());
    let before: Vec<_> = (0..64).step_by(9).map(|x| px(&doc, x, 10)).collect();
    assert!(doc.rasterize(id));
    assert!(matches!(
        doc.layer(id).unwrap().props.kind,
        LayerKind::Raster
    ));
    let after: Vec<_> = (0..64).step_by(9).map(|x| px(&doc, x, 10)).collect();
    assert_eq!(before, after);
    assert!(!doc.rasterize(id), "already pixels");
}

#[test]
fn the_project_file_keeps_a_fill_layer_editable() {
    let (doc, id) = with_fill(left_to_right());
    let back = project::from_bytes(&project::to_bytes(&doc).unwrap())
        .unwrap()
        .doc;
    assert_eq!(
        back.layer(id).unwrap().props.kind,
        doc.layer(id).unwrap().props.kind
    );
    assert_eq!(px(&back, 5, 5), px(&doc, 5, 5));
}

#[test]
fn a_psd_keeps_a_fill_layer() {
    let (doc, _) = with_fill(Fill::Solid(RED));
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let back = psd::from_bytes(&bytes).unwrap().doc;
    assert_eq!(px(&back, 30, 30), RED);
    let fill = back.layers().find(|l| l.props.name == "Fill 1").unwrap();
    let red = Box::new(Fill::Solid(RED));
    assert_eq!(fill.props.kind, LayerKind::Fill(red));
}

#[test]
fn a_psd_keeps_comps_and_defined_patterns() {
    let mut doc = Document::new(16, 16, Some(WHITE));
    doc.add_comp("Before", [true, true, true]);
    doc.define_pattern("One", 1, 1, vec![RED]);
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    // What a comp says about the look of the layers is the one thing left out.
    assert!(
        warnings.iter().any(|w| w.contains("Layer comps")),
        "{warnings:?}"
    );
    let back = psd::from_bytes(&bytes).unwrap().doc;
    assert_eq!(back.extras.comps[0].name, "Before");
    assert_eq!(back.extras.patterns[0].name, "One");
}

#[test]
fn a_comp_brings_back_visibility_and_leaves_the_rest() {
    let (mut doc, id) = with_fill(Fill::Solid(RED));
    let comp = doc.add_comp("Red on", [true, false, false]);
    doc.layer_mut(id).unwrap().props.visible = false;
    doc.layer_mut(id).unwrap().props.opacity = 0.3;
    assert_eq!(px(&doc, 5, 5), WHITE);
    assert!(doc.apply_comp(comp));
    assert_eq!(px(&doc, 5, 5)[0], 255);
    assert!(
        (doc.layer(id).unwrap().props.opacity - 0.3).abs() < 1e-6,
        "appearance not part of this comp"
    );
    assert!(doc.rename_comp(comp, "Renamed"));
    assert_eq!(doc.extras.comps[0].name, "Renamed");
    assert!(doc.remove_comp(comp));
    assert!(!doc.apply_comp(comp));
}
