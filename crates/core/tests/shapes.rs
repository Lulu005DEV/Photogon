//! Shape outlines, fills and strokes.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use photogon_core::doc::{LineCap, LineJoin, ShapeKind, ShapeSpec, StrokeAlign, StrokeStyle};
use photogon_core::fill::{Builtin, ColorRamp, Fill, GradientFill, PatternFill, PatternRef};
use photogon_core::tile::Plane;
use photogon_core::vector::{render_shape, render_shape_in};

type Ink = Plane<[u8; 4]>;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn shape(kind: ShapeKind, w: f32, h: f32) -> ShapeSpec {
    ShapeSpec {
        kind,
        width: w,
        height: h,
        fill: Some(RED),
        ..ShapeSpec::default()
    }
}

fn alpha(p: &Ink, x: i32, y: i32) -> u8 {
    p.get(x, y)[3]
}

fn area(p: &Ink) -> usize {
    let b = p.alpha_bounds();
    let mut n = 0;
    for y in b.y..b.bottom() {
        for x in b.x..b.right() {
            n += usize::from(alpha(p, x, y) > 127);
        }
    }
    n
}

#[test]
fn each_corner_has_its_own_radius() {
    let p = render_shape(&shape(
        ShapeKind::RoundedRect {
            radii: [30.0, 0.0, 30.0, 0.0],
        },
        100.0,
        60.0,
    ));
    assert_eq!(alpha(&p, 1, 1), 0, "top left is cut");
    assert_eq!(alpha(&p, 98, 1), 255, "top right is square");
    assert_eq!(alpha(&p, 98, 58), 0, "bottom right is cut");
    assert_eq!(alpha(&p, 1, 58), 255, "bottom left is square");
    // 0.1.0's single radius still gives four equal corners.
    let q = render_shape(&shape(ShapeKind::Rectangle { radius: 30.0 }, 100.0, 60.0));
    assert!(
        [(1, 1), (98, 1), (98, 58), (1, 58)]
            .iter()
            .all(|&(x, y)| alpha(&q, x, y) == 0)
    );
}

#[test]
fn radii_larger_than_the_sides_are_shrunk_to_fit() {
    let p = render_shape(&shape(
        ShapeKind::RoundedRect { radii: [500.0; 4] },
        80.0,
        40.0,
    ));
    // It becomes a pill, and the middle is still filled.
    assert_eq!(alpha(&p, 40, 20), 255);
    assert_eq!(alpha(&p, 1, 1), 0);
}

#[test]
fn a_triangle_points_up_and_its_corners_can_be_rounded() {
    let sharp = render_shape(&shape(ShapeKind::Triangle { radius: 0.0 }, 100.0, 80.0));
    assert_eq!(alpha(&sharp, 50, 4), 255, "the apex is at the top middle");
    assert_eq!(alpha(&sharp, 5, 4), 0);
    assert_eq!(alpha(&sharp, 3, 77), 255, "the base corners reach the box");
    let round = render_shape(&shape(ShapeKind::Triangle { radius: 20.0 }, 100.0, 80.0));
    assert_eq!(alpha(&round, 1, 78), 0, "a rounded corner is cut away");
    assert!(area(&round) < area(&sharp));
}

#[test]
fn star_options_change_the_outline() {
    let kind = |points, ratio, radius, smooth| ShapeKind::Star {
        points,
        ratio,
        radius,
        smooth,
    };
    let fat = render_shape(&shape(kind(5, 0.7, 0.0, false), 100.0, 100.0));
    let thin = render_shape(&shape(kind(5, 0.3, 0.0, false), 100.0, 100.0));
    assert!(area(&fat) > area(&thin) + 500, "a higher ratio fills more");
    assert_eq!(alpha(&thin, 50, 9), 255, "a point reaches the top");
    let rounded = render_shape(&shape(kind(5, 0.4, 8.0, false), 100.0, 100.0));
    let sharp = render_shape(&shape(kind(5, 0.4, 0.0, false), 100.0, 100.0));
    assert!(
        area(&rounded) < area(&sharp),
        "rounded points lose their tips"
    );
    let smooth = render_shape(&shape(kind(5, 0.4, 0.0, true), 100.0, 100.0));
    assert!(
        area(&smooth) > area(&sharp),
        "smooth indents fill the notches"
    );
    let eight = render_shape(&shape(kind(8, 0.5, 0.0, false), 100.0, 100.0));
    assert!(area(&eight) != area(&thin));
}

#[test]
fn gradient_and_pattern_fills() {
    let mut spec = shape(ShapeKind::Rectangle { radius: 0.0 }, 100.0, 40.0);
    spec.paint = Some(Fill::Gradient(GradientFill {
        ramp: ColorRamp::two(RED, BLUE),
        angle: 0.0,
        ..GradientFill::default()
    }));
    let p = render_shape(&spec);
    let (left, right) = (p.get(3, 20), p.get(96, 20));
    assert!(left[0] > 200 && left[2] < 60, "red on the left: {left:?}");
    assert!(
        right[2] > 200 && right[0] < 60,
        "blue on the right: {right:?}"
    );
    // The gradient is cut to the outline.
    assert_eq!(alpha(&p, 120, 20), 0);

    spec.paint = Some(Fill::Pattern(PatternFill {
        pattern: PatternRef::Builtin(Builtin::Checker),
        ..PatternFill::default()
    }));
    let q = render_shape_in(&spec, &[]);
    let mut seen = std::collections::BTreeSet::new();
    for y in 2..38 {
        for x in 2..98 {
            seen.insert(q.get(x, y));
        }
    }
    assert!(seen.len() >= 2, "a pattern has more than one shade");
    // With the fill switched off nothing shows, whatever the paint.
    spec.fill = None;
    assert_eq!(render_shape(&spec).alpha_bounds().area(), 0);
}

fn stroked(align: StrokeAlign) -> ShapeSpec {
    ShapeSpec {
        fill: None,
        stroke: Some(StrokeStyle {
            align,
            ..StrokeStyle::solid(BLUE, 10.0)
        }),
        transform: [1.0, 0.0, 0.0, 1.0, 30.0, 30.0],
        ..shape(ShapeKind::Rectangle { radius: 0.0 }, 40.0, 40.0)
    }
}

#[test]
fn a_stroke_can_sit_on_either_side_of_the_edge() {
    // The left edge is at x = 30; probe 2 pixels each side of it.
    let centre = render_shape(&stroked(StrokeAlign::Centre));
    assert_eq!((alpha(&centre, 27, 50), alpha(&centre, 33, 50)), (255, 255));
    let inside = render_shape(&stroked(StrokeAlign::Inside));
    assert_eq!((alpha(&inside, 27, 50), alpha(&inside, 33, 50)), (0, 255));
    assert_eq!(
        alpha(&inside, 38, 50),
        255,
        "reaches the full width inwards"
    );
    let outside = render_shape(&stroked(StrokeAlign::Outside));
    assert_eq!((alpha(&outside, 27, 50), alpha(&outside, 33, 50)), (255, 0));
    assert_eq!(
        alpha(&outside, 21, 50),
        255,
        "reaches the full width outwards"
    );
}

#[test]
fn dashes_caps_and_joins() {
    let line = |style: StrokeStyle| ShapeSpec {
        fill: None,
        stroke: Some(style),
        transform: [1.0, 0.0, 0.0, 1.0, 10.0, 20.0],
        ..shape(ShapeKind::Line, 200.0, 0.0)
    };
    let base = StrokeStyle {
        cap: LineCap::Butt,
        ..StrokeStyle::solid(BLUE, 6.0)
    };
    let runs = |p: &Ink| {
        (0..220)
            .map(|x| alpha(p, x, 20) > 127)
            .collect::<Vec<_>>()
            .windows(2)
            .filter(|w| w[0] != w[1])
            .count()
    };
    assert_eq!(
        runs(&render_shape(&line(base))),
        2,
        "a solid line is one run"
    );
    let dashed = StrokeStyle {
        dash: [2.0, 2.0],
        ..base
    };
    // Dashes 12 pixels long with 12 gaps, over 200 pixels.
    let n = runs(&render_shape(&line(dashed)));
    assert!((14..=18).contains(&n), "about eight dashes, got {n} edges");
    // A butt cap stops at the end; a square cap goes a half width past it.
    let butt = render_shape(&line(base));
    let square = render_shape(&line(StrokeStyle {
        cap: LineCap::Square,
        ..base
    }));
    assert_eq!((alpha(&butt, 8, 20), alpha(&square, 8, 20)), (0, 255));

    // At a corner, a mitre reaches the outer corner and a bevel does not.
    let corner = |join| {
        let mut s = stroked(StrokeAlign::Centre);
        s.stroke = s.stroke.map(|l| StrokeStyle { join, ..l });
        render_shape(&s)
    };
    assert_eq!(alpha(&corner(LineJoin::Miter), 25, 25), 255);
    assert_eq!(alpha(&corner(LineJoin::Bevel), 25, 25), 0);
    assert_eq!(alpha(&corner(LineJoin::Round), 25, 25), 0);
}
