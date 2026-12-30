//! Curvature, freeform and anchor editing of pen paths.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kurbo::Affine;
use photogon_core::doc::{Anchor, PenPath, SubPath, fit_stroke};

fn path(points: &[[f32; 2]], closed: bool) -> PenPath {
    PenPath {
        name: "P".into(),
        subpaths: vec![SubPath {
            anchors: points.iter().map(|&p| Anchor::corner(p)).collect(),
            closed,
            op: None,
        }],
        ..PenPath::default()
    }
}

#[test]
fn a_flowing_point_follows_the_line_between_its_neighbours() {
    let a = Anchor::flowing(Some([0.0, 0.0]), [30.0, 30.0], Some([60.0, 0.0]));
    assert_eq!(a.point, [30.0, 30.0]);
    // Level neighbours put the handles level, on either side.
    assert!((a.after[1] - 30.0).abs() < 1e-4 && (a.before[1] - 30.0).abs() < 1e-4);
    assert!(a.after[0] > 30.0 && a.before[0] < 30.0);
    assert!((a.after[0] - 30.0 - (30.0 - a.before[0])).abs() < 1e-4);
    // An end with one neighbour has a handle along the segment, so it
    // starts straight.
    let end = Anchor::flowing(None, [0.0, 0.0], Some([30.0, 0.0]));
    assert!((end.after[1]).abs() < 1e-4 && end.after[0] > 0.0);
    assert!(Anchor::flowing(None, [5.0, 5.0], None).is_corner());
}

#[test]
fn clicks_flow_into_a_curve_and_corners_stay_corners() {
    let mut p = path(
        &[[0.0, 0.0], [50.0, 40.0], [100.0, 0.0], [150.0, 40.0]],
        false,
    );
    let sub = &mut p.subpaths[0];
    sub.flow(|i| i != 2);
    assert!(!sub.anchors[1].is_corner(), "an auto point has handles");
    assert!(
        sub.anchors[2].is_corner(),
        "an excluded point stays a corner"
    );
    // A closed run wraps round, so the first point gets a handle on both sides.
    let mut ring = path(&[[0.0, 0.0], [50.0, 0.0], [50.0, 50.0], [0.0, 50.0]], true);
    ring.subpaths[0].flow(|_| true);
    assert!(ring.subpaths[0].anchors.iter().all(|a| !a.is_corner()));
}

#[test]
fn a_point_can_be_added_inside_a_segment_without_changing_the_shape() {
    let mut p = path(&[[0.0, 0.0], [100.0, 0.0]], false);
    p.subpaths[0].anchors[0].after = [30.0, 60.0];
    p.subpaths[0].anchors[1].before = [70.0, 60.0];
    let before = p.commands();
    let near = p.nearest([50.0, 45.0], 5.0).expect("on the curve");
    assert_eq!((near.sub, near.segment), (0, 0));
    assert!((near.t - 0.5).abs() < 0.05);
    let at = p.subpaths[0].split(near.segment, near.t).unwrap();
    assert_eq!(at, 1);
    assert_eq!(p.subpaths[0].anchors.len(), 3);
    // Every point of the old curve is still on the new path.
    let probe =
        |p: &PenPath, t_pts: &[[f32; 2]]| t_pts.iter().all(|&q| p.nearest(q, 0.05).is_some());
    let samples: Vec<[f32; 2]> = (1..10)
        .map(|i| {
            let t = i as f32 / 10.0;
            let u = 1.0 - t;
            let (a, b, c, d) = ([0.0, 0.0], [30.0, 60.0], [70.0, 60.0], [100.0, 0.0]);
            [0, 1].map(|k| {
                u * u * u * a[k]
                    + 3.0 * u * u * t * b[k]
                    + 3.0 * u * t * t * c[k]
                    + t * t * t * d[k]
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|v| [v[0], v[1]])
        .collect();
    assert!(probe(&p, &samples), "the curve did not move");
    assert_ne!(p.commands(), before);
    assert!(
        !p.subpaths[0].anchors[1].is_corner(),
        "the new point is smooth"
    );
}

#[test]
fn splitting_a_straight_line_adds_a_corner_and_the_closing_segment_works() {
    let mut p = path(&[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]], true);
    assert_eq!(p.subpaths[0].segments(), 3);
    let near = p.nearest([50.0, 52.0], 4.0).expect("on the closing edge");
    assert_eq!(near.segment, 2, "the diagonal back to the start");
    let at = p.subpaths[0].split(near.segment, near.t).unwrap();
    assert_eq!(at, 3, "added at the end of the list");
    assert!(p.subpaths[0].anchors[at].is_corner());
    let [x, y] = p.subpaths[0].anchors[at].point;
    assert!((x - 50.0).abs() < 2.0 && (y - 50.0).abs() < 2.0);
    assert!(p.nearest([300.0, 300.0], 5.0).is_none());
}

#[test]
fn a_path_can_be_moved_scaled_and_measured() {
    let mut p = path(&[[10.0, 10.0], [50.0, 10.0], [50.0, 30.0]], true);
    let b = p.point_bounds().unwrap();
    assert_eq!((b.x0, b.y0, b.x1, b.y1), (10.0, 10.0, 50.0, 30.0));
    p.transform(Affine::translate((5.0, -10.0)) * Affine::scale(2.0));
    let b = p.point_bounds().unwrap();
    assert_eq!((b.x0, b.y0, b.x1, b.y1), (25.0, 10.0, 105.0, 50.0));
    assert!(PenPath::default().point_bounds().is_none());
}

#[test]
fn a_freehand_stroke_becomes_a_few_smooth_curves() {
    // A circle of radius 80 sampled every few pixels with a little wobble.
    let points: Vec<[f32; 2]> = (0..=100)
        .map(|i| {
            let a = i as f32 / 100.0 * std::f32::consts::TAU;
            let wobble = if i % 2 == 0 { 0.4 } else { -0.4 };
            [
                200.0 + (80.0 + wobble) * a.cos(),
                200.0 + (80.0 + wobble) * a.sin(),
            ]
        })
        .collect();
    let anchors = fit_stroke(&points, 3.0);
    assert!(
        (3..=16).contains(&anchors.len()),
        "a circle needs few anchors, got {}",
        anchors.len()
    );
    assert!(anchors.iter().filter(|a| !a.is_corner()).count() >= 2);
    // The fitted path stays near the stroke.
    let fitted = PenPath {
        name: "F".into(),
        subpaths: vec![SubPath {
            anchors,
            closed: false,
            op: None,
        }],
        ..PenPath::default()
    };
    assert!(
        points
            .iter()
            .step_by(7)
            .all(|&q| fitted.nearest(q, 4.0).is_some())
    );
    // A straight stroke stays a line.
    let line: Vec<[f32; 2]> = (0..30).map(|i| [i as f32 * 4.0, i as f32 * 2.0]).collect();
    assert!(fit_stroke(&line, 1.0).len() <= 3);
    assert!(fit_stroke(&[[1.0, 1.0]], 1.0).len() <= 1);
}

#[test]
fn a_whole_loop_and_a_sharp_corner_are_fitted_sensibly() {
    // A full turn used to confuse the fitter: 37 points gave 79 anchors.
    let ring: Vec<[f32; 2]> = (0..=36)
        .map(|i| {
            let a = i as f32 / 36.0 * std::f32::consts::TAU;
            [120.0 + 70.0 * a.cos(), 120.0 + 70.0 * a.sin()]
        })
        .collect();
    let anchors = fit_stroke(&ring, 2.5);
    assert!((4..=10).contains(&anchors.len()), "{}", anchors.len());
    // An L shape keeps its corner, with a straight run on each side.
    let mut ell: Vec<[f32; 2]> = (0..=20).map(|i| [10.0 + i as f32 * 5.0, 10.0]).collect();
    ell.extend((1..=20).map(|i| [110.0, 10.0 + i as f32 * 5.0]));
    let anchors = fit_stroke(&ell, 2.0);
    assert_eq!(anchors.len(), 3, "{anchors:?}");
    assert!(anchors[1].point[0] > 100.0 && anchors[1].point[1] < 20.0);
    // The handles on the two sides are not in line: it is a corner, not a bend.
    let c = &anchors[1];
    let (b, a) = (
        [c.before[0] - c.point[0], c.before[1] - c.point[1]],
        [c.after[0] - c.point[0], c.after[1] - c.point[1]],
    );
    assert!((b[0] * a[1] - b[1] * a[0]).abs() > 50.0, "{c:?}");
}
