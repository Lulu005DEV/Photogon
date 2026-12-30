//! Resizing, turning and measuring shapes that stay live, arrowheads,
//! strokes in a gradient, and shapes as paths.
#![allow(clippy::unwrap_used)]

use kurbo::Rect;
use photogon_core::doc::{Arrowheads, ShapeKind, ShapeSpec, StrokeStyle};
use photogon_core::fill::{Fill, GradientFill};
use photogon_core::vector::live::{self, Numbers};
use photogon_core::vector::{path_of_shape, render_shape};

const RED: [u8; 4] = [255, 0, 0, 255];

fn rect(radius: f32) -> ShapeSpec {
    ShapeSpec {
        kind: ShapeKind::Rectangle { radius },
        width: 200.0,
        height: 100.0,
        fill: Some(RED),
        transform: [1.0, 0.0, 0.0, 1.0, 50.0, 60.0],
        ..ShapeSpec::default()
    }
}

#[test]
fn a_resized_rectangle_keeps_its_corner_radius() {
    let mut s = rect(20.0);
    let n = live::numbers(&s).unwrap();
    assert_eq!((n.w, n.h, n.x, n.y), (200.0, 100.0, 50.0, 60.0));
    live::set_numbers(
        &mut s,
        Numbers {
            w: 400.0,
            x: 10.0,
            ..n
        },
    );
    assert_eq!((s.width, s.height), (400.0, 100.0));
    assert_eq!(s.kind, ShapeKind::Rectangle { radius: 20.0 });
    let n = live::numbers(&s).unwrap();
    assert_eq!((n.w, n.x, n.y), (400.0, 10.0, 60.0));
}

#[test]
fn turning_keeps_the_middle_and_the_size() {
    let mut s = rect(0.0);
    let before = live::middle(&s).unwrap();
    let n = live::numbers(&s).unwrap();
    live::set_numbers(&mut s, Numbers { angle: 90.0, ..n });
    let after = live::middle(&s).unwrap();
    assert!((before - after).hypot() < 1e-6);
    let n = live::numbers(&s).unwrap();
    assert!((n.angle - 90.0).abs() < 1e-6 && (n.w - 200.0).abs() < 1e-3);
    assert!((n.x - 100.0).abs() < 0.01, "stands upright now: {n:?}");
}

#[test]
fn dragging_the_left_edge_of_a_turned_shape_leaves_the_right_one() {
    let mut s = rect(0.0);
    let middle = live::middle(&s).unwrap();
    live::turn(&mut s, 30.0, middle);
    let right = |s: &ShapeSpec| {
        kurbo::Affine::new(s.transform) * kurbo::Point::new(f64::from(s.width), 50.0)
    };
    let before = right(&s);
    let from = live::local_box(&s).unwrap();
    live::resize(&mut s, from, Rect { x0: 60.0, ..from });
    assert_eq!(s.width, 140.0);
    assert!((right(&s) - before).hypot() < 1e-3);
}

#[test]
fn a_path_shape_scales_its_points() {
    let commands = photogon_core::vector::pen_of("", &[]).commands();
    assert!(commands.is_empty());
    let path = path_of_shape(&rect(0.0), (5, 0), "P");
    let mut s = ShapeSpec {
        kind: ShapeKind::Path {
            commands: path.commands(),
            holes: true,
        },
        fill: Some(RED),
        ..ShapeSpec::default()
    };
    let n = live::numbers(&s).unwrap();
    assert_eq!((n.w, n.h, n.x), (200.0, 100.0, 55.0));
    live::set_numbers(&mut s, Numbers { h: 50.0, ..n });
    let n = live::numbers(&s).unwrap();
    assert!(
        (n.h - 50.0).abs() < 1e-3 && (n.y - 60.0).abs() < 1e-3,
        "{n:?}"
    );
}

#[test]
fn an_ellipse_becomes_four_smooth_points() {
    let s = ShapeSpec {
        kind: ShapeKind::Ellipse,
        ..rect(0.0)
    };
    let p = path_of_shape(&s, (0, 0), "E");
    assert_eq!(p.subpaths.len(), 1);
    assert_eq!(p.subpaths[0].anchors.len(), 4);
    assert!(p.subpaths[0].closed);
    assert_eq!(p.subpaths[0].anchors[0].point, [150.0, 60.0]);
    assert_eq!(
        path_of_shape(&rect(0.0), (0, 0), "").subpaths[0]
            .anchors
            .len(),
        4
    );
    let round = path_of_shape(&rect(10.0), (0, 0), "");
    assert_eq!(round.subpaths[0].anchors.len(), 8);
}

#[test]
fn an_arrow_has_a_wide_head_and_a_thin_shaft() {
    let s = ShapeSpec {
        kind: ShapeKind::Arrow {
            heads: Arrowheads {
                end: true,
                ..Arrowheads::default()
            },
        },
        width: 300.0,
        height: 0.0,
        fill: None,
        stroke: Some(StrokeStyle::solid(RED, 6.0)),
        transform: [1.0, 0.0, 0.0, 1.0, 20.0, 100.0],
        ..ShapeSpec::default()
    };
    let p = render_shape(&s);
    assert_eq!(p.get(100, 100), RED, "the shaft");
    assert_eq!(p.get(100, 108)[3], 0, "is thin");
    assert_eq!(p.get(265, 110), RED, "the head is wide at its back");
    assert_eq!(p.get(318, 108)[3], 0, "and narrow at its tip");
}

#[test]
fn a_stroke_can_be_a_gradient() {
    let mut s = rect(0.0);
    s.fill = None;
    s.stroke = Some(StrokeStyle::solid(RED, 10.0));
    s.stroke_paint = Some(Fill::Gradient(GradientFill {
        angle: 90.0,
        ..GradientFill::default()
    }));
    let p = render_shape(&s);
    let (top, bottom) = (p.get(150, 60), p.get(150, 160));
    assert_ne!(top, bottom, "it changes from top to bottom: {top:?}");
    assert_eq!(p.get(150, 110)[3], 0, "the inside stays empty");
}
