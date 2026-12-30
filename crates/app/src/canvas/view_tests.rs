//! Tests of zooming, turning and panning.

use super::view::*;
use egui::{Pos2, Rect, pos2, vec2};

#[test]
fn zooming_keeps_the_anchor_still() {
    let mut view = View::new(400, 300);
    let anchor = pos2(100.0, 120.0);
    let before = view.to_doc(anchor);
    view.zoom_at(anchor, 4.0);
    assert!((view.to_doc(anchor) - before).length() < 1e-3);
    assert!((view.to_screen(before) - anchor).length() < 1e-3);
}

#[test]
fn a_turned_view_still_maps_both_ways() {
    let mut view = View::new(400, 300);
    view.zoom = 2.0;
    view.rotate_to(0.7);
    let spot = pos2(120.0, 40.0);
    assert!((view.to_doc(view.to_screen(spot)) - spot).length() < 1e-3);
    // The centre stays under the middle of the area.
    assert!((view.to_screen(view.center) - view.area.center()).length() < 1e-4);
    // A quarter turn clockwise: document right becomes screen down.
    view.zoom = 1.0;
    view.rotate_to(std::f32::consts::FRAC_PI_2);
    let right = view.to_screen(view.center + vec2(10.0, 0.0)) - view.area.center();
    assert!(right.x.abs() < 1e-3 && (right.y - 10.0).abs() < 1e-3);
    view.zoom_at(pos2(300.0, 200.0), 4.0);
    let anchor = view.to_doc(pos2(300.0, 200.0));
    view.pan(vec2(20.0, -10.0));
    assert!(view.to_screen(anchor).distance(pos2(320.0, 190.0)) < 1e-2);
}

#[test]
fn fit_and_steps() {
    let mut view = View::new(4000, 3000);
    view.fit(4000, 3000);
    assert!(view.zoom < 0.2);
    view.step_zoom(true);
    assert!((view.zoom - 0.25).abs() < 1e-6);
    view.step_zoom(false);
    assert!((view.zoom - 0.125).abs() < 1e-6);
}

#[test]
fn a_glide_ends_where_the_zoom_would_have_jumped() {
    let mut jump = View::new(400, 300);
    let anchor = pos2(100.0, 120.0);
    let mut view = jump;
    jump.zoom_at(anchor, 4.0);
    view.glide(Some(10.0), |v| v.zoom_at(anchor, 4.0));
    assert_eq!(view.zoom, 1.0, "it has not moved yet");
    let spot = view.to_doc(anchor);
    assert!(view.advance(10.05));
    assert!(view.zoom > 1.0 && view.zoom < 4.0);
    assert!((view.to_doc(anchor) - spot).length() < 1e-2, "still there");
    assert!(!view.advance(11.0));
    assert_eq!((view.zoom, view.center), (jump.zoom, jump.center));
    // A second step starts from where the first was going.
    view.glide(Some(20.0), |v| v.step_zoom(true));
    view.glide(Some(20.01), |v| v.step_zoom(true));
    view.advance(30.0);
    assert_eq!(view.zoom, 16.0);
}

#[test]
fn without_overscroll_the_picture_stays_in_the_window() {
    let mut view = View::new(400, 300);
    view.area = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
    view.center = pos2(-500.0, 900.0);
    view.keep_in((400, 300));
    assert_eq!(
        view.center,
        pos2(200.0, 150.0),
        "it fits, so it is centered"
    );
    view.zoom = 4.0;
    view.center = pos2(-500.0, 900.0);
    view.keep_in((400, 300));
    assert_eq!(view.center, pos2(100.0, 225.0), "its edge is at the edge");
}

#[test]
fn a_picture_at_100_percent_lies_on_whole_pixels() {
    for (w, h) in [(800, 500), (801, 501), (33, 34)] {
        for ppp in [1.0, 1.5] {
            let mut view = View::new(w, h);
            view.area = Rect::from_min_size(pos2(78.0, 89.0), vec2(1197.0, 888.0));
            view.pixels_per_point = ppp;
            for corner in [pos2(0.0, 0.0), pos2(w as f32, h as f32)] {
                let at = view.to_screen(corner) * ppp;
                assert!((at - at.round()).length() < 0.01, "{w} x {h}: {at:?}");
                let back = view.to_doc(view.to_screen(corner));
                assert!(back.distance(corner) < 0.01);
            }
        }
    }
}
