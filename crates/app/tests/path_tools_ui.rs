//! Freeform Pen, Curvature Pen, Add Anchor Point, Path Selection, Direct
//! Selection and the Paths panel.

#![allow(clippy::unwrap_used)]

mod common;

use common::{choose, click_apart as click, paths, run, steps, trace, triangle, with_document};
use egui::Key;
use photogon::commands::Command;
use photogon::tools::Tool;

#[test]
fn the_freeform_pen_fits_curves_to_a_dragged_line() {
    let mut h = with_document(240, 240);
    choose(&mut h, Tool::FreeformPen);
    let circle: Vec<(f32, f32)> = (0..=36)
        .map(|i| {
            let a = i as f32 / 36.0 * std::f32::consts::TAU;
            (120.0 + 70.0 * a.cos(), 120.0 + 70.0 * a.sin())
        })
        .collect();
    let before = steps(&h);
    trace(&mut h, &circle);
    let all = paths(&h);
    let sub = &all[0].subpaths[0];
    assert!(
        (3..=12).contains(&sub.anchors.len()),
        "a smooth circle needs few points, not one per mouse move: {}",
        sub.anchors.len()
    );
    assert!(sub.closed, "ending near the start closes the path");
    assert!(steps(&h) > before);
}

#[test]
fn the_curvature_pen_rounds_the_line_through_clicked_points() {
    let mut h = with_document(240, 240);
    choose(&mut h, Tool::CurvaturePen);
    for p in [(30.0, 150.0), (120.0, 40.0), (210.0, 150.0)] {
        click(&mut h, p);
    }
    h.key_press(Key::Enter);
    h.run_steps(5);
    let all = paths(&h);
    let anchors = &all[0].subpaths[0].anchors;
    assert_eq!(anchors.len(), 3);
    assert!(!anchors[1].is_corner(), "the middle point has handles");
    assert!(
        anchors[1].after[0] > anchors[1].point[0],
        "the handle leans along the line of travel"
    );
}

#[test]
fn add_anchor_point_puts_a_point_inside_a_segment_without_changing_the_shape() {
    let mut h = with_document(240, 240);
    triangle(&mut h, (20.0, 20.0), (220.0, 20.0), (120.0, 200.0));
    assert_eq!(paths(&h)[0].subpaths[0].anchors.len(), 3);
    choose(&mut h, Tool::AddAnchor);
    click(&mut h, (120.0, 20.0));
    let all = paths(&h);
    let anchors = &all[0].subpaths[0].anchors;
    assert_eq!(anchors.len(), 4);
    let added = anchors
        .iter()
        .find(|a| (a.point[0] - 120.0).abs() < 4.0)
        .unwrap();
    assert!(
        (added.point[1] - 20.0).abs() < 1.0,
        "on the edge, not beside it: {added:?}"
    );
    run(&mut h, Command::Undo);
    assert_eq!(paths(&h)[0].subpaths[0].anchors.len(), 3);
}

#[test]
fn clicking_away_from_the_line_adds_nothing() {
    let mut h = with_document(240, 240);
    triangle(&mut h, (20.0, 20.0), (220.0, 20.0), (120.0, 200.0));
    choose(&mut h, Tool::AddAnchor);
    click(&mut h, (120.0, 100.0));
    assert_eq!(paths(&h)[0].subpaths[0].anchors.len(), 3);
}

#[test]
fn path_selection_moves_a_whole_subpath_in_one_step() {
    let mut h = with_document(300, 240);
    triangle(&mut h, (20.0, 20.0), (100.0, 20.0), (60.0, 100.0));
    choose(&mut h, Tool::Pen);
    for p in [(180.0, 20.0), (260.0, 20.0), (220.0, 100.0), (180.0, 20.0)] {
        click(&mut h, p);
    }
    h.key_press(Key::Escape);
    h.run_steps(30);
    assert_eq!(paths(&h)[0].subpaths.len(), 2);
    let before = steps(&h);
    choose(&mut h, Tool::PathSelect);
    // Press inside the first triangle, drag to the right.
    trace(&mut h, &[(60.0, 50.0), (80.0, 50.0), (100.0, 50.0)]);
    let all = paths(&h);
    let first = &all[0].subpaths[0].anchors;
    let second = &all[0].subpaths[1].anchors;
    assert!((first[0].point[0] - 60.0).abs() < 1.0, "{:?}", first[0]);
    assert!(
        (second[0].point[0] - 180.0).abs() < 0.5,
        "the other one stays"
    );
    assert_eq!(steps(&h), before + 1);
    run(&mut h, Command::Undo);
    assert!((paths(&h)[0].subpaths[0].anchors[0].point[0] - 20.0).abs() < 0.5);
}

#[test]
fn direct_selection_moves_one_point_and_deletes_a_marquee_of_points() {
    let mut h = with_document(300, 240);
    choose(&mut h, Tool::Pen);
    for p in [
        (40.0, 40.0),
        (140.0, 40.0),
        (140.0, 140.0),
        (40.0, 140.0),
        (40.0, 40.0),
    ] {
        click(&mut h, p);
    }
    h.key_press(Key::Escape);
    h.run_steps(30);
    assert_eq!(paths(&h)[0].subpaths[0].anchors.len(), 4);

    choose(&mut h, Tool::DirectSelect);
    trace(&mut h, &[(140.0, 140.0), (150.0, 160.0), (170.0, 200.0)]);
    let all = paths(&h);
    let anchors = &all[0].subpaths[0].anchors;
    assert!(
        (anchors[2].point[0] - 170.0).abs() < 1.0,
        "{:?}",
        anchors[2]
    );
    assert!((anchors[2].point[1] - 200.0).abs() < 1.0);
    assert!((anchors[0].point[0] - 40.0).abs() < 0.5, "the others stay");

    // A box around the two left points picks them; Delete removes them.
    trace(&mut h, &[(10.0, 10.0), (60.0, 100.0), (60.0, 160.0)]);
    h.key_press(Key::Delete);
    h.run_steps(5);
    assert_eq!(paths(&h)[0].subpaths[0].anchors.len(), 2);
}
