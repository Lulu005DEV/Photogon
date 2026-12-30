//! Brush, eraser, fill, gradient, eyedropper, move and crop.

#![allow(clippy::unwrap_used)]

use photogon_core::color::{BLACK, WHITE};
use photogon_core::composite::flatten;
use photogon_core::paint::fill::{FloodSettings, bucket};
use photogon_core::paint::gradient::{Gradient, GradientShape, apply};
use photogon_core::paint::{BrushSettings, Stroke, StrokeMode, sample_color};
use photogon_core::transform::crop;
use photogon_core::{Document, IRect};

const RED: [u8; 4] = [255, 0, 0, 255];

fn px(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    flatten(doc)[(y * doc.width as i32 + x) as usize]
}

fn brush(size: f32, opacity: f32) -> BrushSettings {
    BrushSettings {
        size,
        hardness: 1.0,
        opacity,
        ..BrushSettings::default()
    }
}

#[test]
fn stroke_paints_a_line_with_even_opacity() {
    let mut doc = Document::new(100, 60, Some(WHITE));
    let id = doc.active.unwrap();
    let mode = StrokeMode::Paint(BLACK);
    let mut stroke = Stroke::begin(&mut doc, id, mode, brush(10.0, 0.5), (10.0, 30.0)).unwrap();
    stroke.line_to(&mut doc, (90.0, 30.0));
    stroke.line_to(&mut doc, (10.0, 30.0));
    // Going over the same path again in one stroke does not darken it.
    assert!(px(&doc, 50, 30)[0].abs_diff(127) <= 1);
    assert_eq!(px(&doc, 50, 10), WHITE);
}

#[test]
fn eraser_removes_alpha() {
    let mut doc = Document::new(40, 40, Some(RED));
    let id = doc.active.unwrap();
    Stroke::begin(
        &mut doc,
        id,
        StrokeMode::Erase,
        brush(12.0, 1.0),
        (20.0, 20.0),
    )
    .unwrap();
    assert_eq!(px(&doc, 20, 20)[3], 0);
    assert_eq!(px(&doc, 2, 2), RED);
}

#[test]
fn selection_limits_painting() {
    let mut doc = Document::new(40, 40, Some(WHITE));
    let id = doc.active.unwrap();
    let mut selection = photogon_core::Plane::new(0u8);
    let half = IRect::new(0, 0, 20, 40);
    selection.write_rect(half, &vec![255; half.area()]);
    doc.selection = Some(selection);
    bucket(&mut doc, id, (30, 20), RED, 1.0, FloodSettings::default());
    assert_eq!(px(&doc, 5, 5), RED);
    assert_eq!(px(&doc, 30, 5), WHITE);
}

#[test]
fn bucket_respects_tolerance_and_contiguity() {
    let mut doc = Document::new(30, 10, Some(WHITE));
    let id = doc.active.unwrap();
    let wall = IRect::new(10, 0, 2, 10);
    doc.active_layer_mut()
        .unwrap()
        .write_canvas8(wall, &vec![BLACK; wall.area()]);
    let mut settings = FloodSettings::default();
    assert!(bucket(&mut doc, id, (0, 0), RED, 1.0, settings));
    assert_eq!(px(&doc, 5, 5), RED);
    assert_eq!(px(&doc, 20, 5), WHITE);
    settings.contiguous = false;
    bucket(&mut doc, id, (20, 5), [0, 0, 255, 255], 1.0, settings);
    assert_eq!(px(&doc, 25, 5), [0, 0, 255, 255]);
    assert_eq!(px(&doc, 5, 5), RED);
}

#[test]
fn gradient_runs_from_start_to_end() {
    let mut doc = Document::new(256, 16, Some(WHITE));
    let id = doc.active.unwrap();
    let g = Gradient::two(GradientShape::Linear, BLACK, WHITE, 1.0);
    assert!(apply(&mut doc, id, &g, (0.0, 0.0), (256.0, 0.0)));
    assert!(px(&doc, 0, 8)[0] < 4);
    assert!(px(&doc, 128, 8)[0].abs_diff(128) < 4);
    assert!(px(&doc, 255, 8)[0] > 251);
}

#[test]
fn eyedropper_averages_visible_pixels() {
    let doc = Document::new(10, 10, Some([10, 20, 30, 255]));
    assert_eq!(sample_color(&doc, 0, 0, 5, true), Some([10, 20, 30, 255]));
    assert_eq!(sample_color(&doc, 50, 50, 1, true), None);
    assert_eq!(
        sample_color(&Document::new(4, 4, None), 1, 1, 1, false),
        None
    );
}

#[test]
fn move_and_crop() {
    let mut doc = Document::new(100, 100, Some(WHITE));
    let id = doc.active.unwrap();
    doc.layer_mut(id).unwrap().pixels.set8(10, 10, RED);
    doc.translate_layer(id, 5, 7);
    assert_eq!(px(&doc, 15, 17), RED);
    assert!(crop(&mut doc, IRect::new(10, 10, 40, 30), true));
    assert_eq!((doc.width, doc.height), (40, 30));
    assert_eq!(px(&doc, 5, 7), RED);
    assert_eq!(doc.extent(id), IRect::new(0, 0, 40, 30));
}
