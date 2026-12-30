//! 0.3 Phase 18.7: several planes in Perspective Warp, and Free Transform on
//! paths and points.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, paths, run, settle, steps, triangle, with_block};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::IRect;

fn finish(h: &mut App) {
    h.key_press(Key::Enter);
    settle(h);
    assert!(h.state().transform.is_none());
}

#[test]
fn planes_that_touch_are_joined_and_move_together() {
    let mut h = with_block();
    run(&mut h, Command::PerspectiveWarp);
    // The first plane goes from 56, 42 to 104, 78. A second one beside it.
    drag(&mut h, (118.0, 79.0), (106.0, 41.0));
    let s = h.state().transform.as_ref().unwrap();
    assert_eq!((s.facets.faces.len(), s.facets.from.len()), (2, 6));
    // Delete takes the one away that was drawn last; it comes back.
    h.key_press(Key::Delete);
    settle(&mut h);
    let faces = |h: &App| h.state().transform.as_ref().unwrap().facets.faces.len();
    assert_eq!(faces(&h), 1);
    drag(&mut h, (118.0, 79.0), (106.0, 41.0));
    assert_eq!(faces(&h), 2);
    h.key_press(Key::W);
    settle(&mut h);
    // The shared corner; then every side is made straight again.
    drag(&mut h, (104.0, 42.0), (108.0, 34.0));
    let s = h.state().transform.as_ref().unwrap();
    let moved = s.facets.to[1];
    assert!((moved[0] - 108.0).abs() < 0.6 && (moved[1] - 34.0).abs() < 0.6);
    assert!(s.deform().is_some());
    h.get_by_label("Straighten upright and level sides").click();
    settle(&mut h);
    let s = h.state().transform.as_ref().unwrap();
    let f = &s.facets;
    for [a, b] in f.sides() {
        let (a, b) = (f.to[a], f.to[b]);
        assert!((a[0] - b[0]).abs() < 1e-6 || (a[1] - b[1]).abs() < 1e-6);
    }
    finish(&mut h);
    assert_eq!(steps(&h), 1);
}

#[test]
fn a_path_is_transformed_with_the_box() {
    let mut h = with_block();
    triangle(&mut h, (40.0, 30.0), (120.0, 30.0), (80.0, 90.0));
    choose(&mut h, Tool::PathSelect);
    let before = steps(&h);
    run(&mut h, Command::FreeTransform);
    let s = h.state().transform.as_ref().unwrap();
    assert!(s.path.is_some() && s.layers.is_empty());
    assert_eq!(s.bounds, IRect::new(40, 30, 80, 60));
    // Half as wide, from its right side.
    drag(&mut h, (120.0, 60.0), (80.0, 60.0));
    finish(&mut h);
    let points: Vec<_> = paths(&h)[0].subpaths[0]
        .anchors
        .iter()
        .map(|a| a.point)
        .collect();
    assert_eq!(points, [[40.0, 30.0], [80.0, 30.0], [60.0, 90.0]]);
    assert_eq!(steps(&h), before + 1);
    let tab = h.state().tab().unwrap();
    assert_eq!(tab.history.last_label(), Some("Free Transform Path"));
    let layer = tab.doc.active_layer().unwrap();
    assert_eq!(layer.pixel_bounds(), IRect::new(40, 30, 80, 60));
    run(&mut h, Command::Undo);
    assert_eq!(paths(&h)[0].subpaths[0].anchors[1].point, [120.0, 30.0]);
}

#[test]
fn only_the_picked_points_are_transformed() {
    let mut h = with_block();
    triangle(&mut h, (40.0, 30.0), (120.0, 30.0), (80.0, 90.0));
    choose(&mut h, Tool::DirectSelect);
    // A box round the two points above.
    drag(&mut h, (20.0, 15.0), (140.0, 50.0));
    run(&mut h, Command::TransformDistort);
    let s = h.state().transform.as_ref().unwrap();
    assert_eq!(s.path.as_ref().unwrap().step(), "Free Transform Points");
    assert_eq!((s.bounds.w, s.bounds.h), (80, 1));
    h.key_press(Key::Escape);
    settle(&mut h);
    run(&mut h, Command::FreeTransform);
    drag(&mut h, (100.0, 40.0), (100.0, 60.0));
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(paths(&h)[0].subpaths[0].anchors[2].point, [80.0, 90.0]);
}
